use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{ProviderCredentials, ScrapeStatus};
use jobseekr_domain::ports::{CredentialsRepository, JobScraper, ScraperOutcome};
use serde_json::Value;
use tokio::sync::RwLock;

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{
    extract_adzuna_json_offers, extract_arbeitnow_json_offers, extract_france_travail_v2_json_offers,
    extract_freework_json_offers, extract_jobicy_json_offers, extract_jobs_from_html,
    extract_linkedin_guest_cards, extract_remoteok_json_offers, extract_remotive_json_offers,
};

/// Configuration for a French pure-player job board scraper.
#[derive(Debug, Clone)]
pub struct PlatformScraperConfig {
    pub platform: Platform,
    pub base_url: String,
    pub search_path: String,
    pub query_param: &'static str,
    pub location_param: &'static str,
    pub card_selector: &'static str,
}

/// Generic, high-speed HTML + JSON-LD scraper parameterized per French pure-player platform.
#[derive(Clone)]
pub struct FrenchPlatformScraper {
    config: PlatformScraperConfig,
    http: HttpScraperClient,
    geo: Option<FrenchGeoResolver>,
}

impl FrenchPlatformScraper {
    pub fn new(config: PlatformScraperConfig, http: HttpScraperClient) -> Self {
        Self {
            config,
            http,
            geo: None,
        }
    }

    #[must_use]
    pub fn with_geo(mut self, geo: FrenchGeoResolver) -> Self {
        self.geo = Some(geo);
        self
    }

    pub fn build_search_url(&self, query: Option<&str>, location: Option<&str>) -> String {
        let base = self.config.base_url.trim_end_matches('/');
        let path = self.config.search_path.trim_start_matches('/');
        let mut url_str = format!("{base}/{path}");

        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair(self.config.query_param, q);
                }
                if let Some(loc) = location.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair(self.config.location_param, loc);
                }
            }
            url_str = parsed.to_string();
        }

        url_str
    }
}

#[async_trait]
impl JobScraper for FrenchPlatformScraper {
    fn platform(&self) -> Platform {
        self.config.platform
    }

    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome {
        let resolved_loc = if self.config.platform == Platform::FranceTravail
            && let Some(geo) = &self.geo
            && let Some(loc) = location
        {
            geo.resolve(loc).await.map(|c| c.insee_code)
        } else {
            None
        };
        let effective_loc = resolved_loc.as_deref().or(location);
        let url = self.build_search_url(query, effective_loc);
        match self.http.fetch_html(&url).await {
            FetchResult::Html(html) => {
                let offers = extract_jobs_from_html(
                    &html,
                    self.config.platform,
                    &self.config.base_url,
                    self.config.card_selector,
                );
                ScraperOutcome {
                    platform: self.config.platform,
                    status: ScrapeStatus::Success,
                    offers,
                    error_message: None,
                }
            }
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: self.config.platform,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

/// Scraper for `LinkedIn`'s public guest jobs search endpoint.
#[derive(Clone)]
pub struct LinkedInScraper {
    base_url: String,
    http: HttpScraperClient,
}

impl LinkedInScraper {
    pub fn new(base_url: impl Into<String>, http: HttpScraperClient) -> Self {
        Self {
            base_url: base_url.into(),
            http,
        }
    }

    pub fn build_search_url(&self, query: Option<&str>, location: Option<&str>) -> String {
        let base = self.base_url.trim_end_matches('/');
        let mut url_str = format!("{base}/jobs-guest/jobs/api/seeMoreJobPostings/search");
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("keywords", q);
                }
                let raw_loc = location.map(str::trim).filter(|s| !s.is_empty());
                let is_remote_query = raw_loc.is_some_and(|l| {
                    l.eq_ignore_ascii_case("remote")
                        || l.eq_ignore_ascii_case("télétravail")
                        || l.eq_ignore_ascii_case("teletravail")
                });
                let loc = if is_remote_query {
                    "France"
                } else {
                    raw_loc.unwrap_or("France")
                };
                pairs.append_pair("location", loc);
                if is_remote_query {
                    pairs.append_pair("f_WT", "2");
                }
                pairs.append_pair("start", "0");
            }
            url_str = parsed.to_string();
        }
        url_str
    }
}

#[async_trait]
impl JobScraper for LinkedInScraper {
    fn platform(&self) -> Platform {
        Platform::LinkedIn
    }

    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome {
        let url = self.build_search_url(query, location);
        match self.http.fetch_html(&url).await {
            FetchResult::Html(html) => {
                let mut offers = extract_linkedin_guest_cards(&html, &self.base_url);
                if offers.is_empty() {
                    offers = extract_jobs_from_html(
                        &html,
                        Platform::LinkedIn,
                        &self.base_url,
                        ".base-search-card",
                    );
                }
                ScraperOutcome {
                    platform: Platform::LinkedIn,
                    status: ScrapeStatus::Success,
                    offers,
                    error_message: None,
                }
            }
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::LinkedIn,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

/// Scraper for Free-Work's public JSON API (`/api/job_postings`).
#[derive(Clone)]
pub struct FreeWorkApiScraper {
    base_url: String,
    http: HttpScraperClient,
    geo: Option<FrenchGeoResolver>,
}

impl FreeWorkApiScraper {
    pub fn new(base_url: impl Into<String>, http: HttpScraperClient) -> Self {
        Self {
            base_url: base_url.into(),
            http,
            geo: None,
        }
    }

    #[must_use]
    pub fn with_geo(mut self, geo: FrenchGeoResolver) -> Self {
        self.geo = Some(geo);
        self
    }

    pub fn build_search_url(&self, query: Option<&str>, location_key: Option<&str>) -> String {
        let base = self.base_url.trim_end_matches('/');
        let mut url_str = format!("{base}/api/job_postings");
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("itemsPerPage", "25");
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("search", q);
                }
                if let Some(key) = location_key.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("locationKeys", key);
                }
            }
            url_str = parsed.to_string();
        }
        url_str
    }
}

#[async_trait]
impl JobScraper for FreeWorkApiScraper {
    fn platform(&self) -> Platform {
        Platform::FreeWork
    }

    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome {
        let location_key = if let Some(geo) = &self.geo
            && let Some(loc) = location
        {
            geo.resolve(loc).await.map(|c| c.freework_key)
        } else {
            None
        };
        let url = self.build_search_url(query, location_key.as_deref());
        match self.http.fetch_json(&url).await {
            FetchResult::Html(body) => {
                let mut offers = extract_freework_json_offers(&body, &self.base_url);
                if offers.is_empty() {
                    offers = extract_jobs_from_html(
                        &body,
                        Platform::FreeWork,
                        &self.base_url,
                        "article",
                    );
                }
                ScraperOutcome {
                    platform: Platform::FreeWork,
                    status: ScrapeStatus::Success,
                    offers,
                    error_message: None,
                }
            }
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::FreeWork,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn linkedin(base_url: impl Into<String>, http: HttpScraperClient) -> LinkedInScraper {
    LinkedInScraper::new(base_url, http)
}

pub fn welcome_to_the_jungle(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::WelcomeToTheJungle,
            base_url: base_url.into(),
            search_path: "/fr/jobs".to_string(),
            query_param: "query",
            location_param: "aroundQuery",
            card_selector: "[data-testid='search-results-list-item-wrapper'], article",
        },
        http,
    )
}

pub fn hellowork(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::HelloWork,
            base_url: base_url.into(),
            search_path: "/fr-fr/emploi/recherche.html".to_string(),
            query_param: "k",
            location_param: "l",
            card_selector: "li[data-id-storage-item-id], article.offer-card",
        },
        http,
    )
}

pub fn apec(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::Apec,
            base_url: base_url.into(),
            search_path: "/candidat/recherche-emploi.html/emploi".to_string(),
            query_param: "motsCles",
            location_param: "lieux",
            card_selector: ".card-offer, article",
        },
        http,
    )
}

pub fn freework(base_url: impl Into<String>, http: HttpScraperClient) -> FreeWorkApiScraper {
    FreeWorkApiScraper::new(base_url, http)
}

pub fn france_travail(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::FranceTravail,
            base_url: base_url.into(),
            search_path: "/offres/recherche".to_string(),
            query_param: "motsCles",
            location_param: "lieux",
            card_selector: "li.result, article",
        },
        http,
    )
}

pub fn cadremploi(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::Cadremploi,
            base_url: base_url.into(),
            search_path: "/emploi/liste_offres".to_string(),
            query_param: "motscles",
            location_param: "reg",
            card_selector: ".job-card, article",
        },
        http,
    )
}

pub fn meteojob(base_url: impl Into<String>, http: HttpScraperClient) -> FrenchPlatformScraper {
    FrenchPlatformScraper::new(
        PlatformScraperConfig {
            platform: Platform::Meteojob,
            base_url: base_url.into(),
            search_path: "/jobs".to_string(),
            query_param: "what",
            location_param: "where",
            card_selector: "article.cc-job-offer-list-item__card, li.job-item, article",
        },
        http,
    )
}

/// Scraper for Remotive's public API (`/api/remote-jobs`).
#[derive(Clone)]
pub struct RemotiveApiScraper {
    base_url: String,
    http: HttpScraperClient,
}

#[async_trait]
impl JobScraper for RemotiveApiScraper {
    fn platform(&self) -> Platform {
        Platform::Remotive
    }

    async fn scrape(&self, query: Option<&str>, _location: Option<&str>) -> ScraperOutcome {
        let base = self.base_url.trim_end_matches('/');
        let mut url_str = format!("{base}/api/remote-jobs");
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("limit", "50");
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("search", q);
                }
            }
            url_str = parsed.to_string();
        }
        match self.http.fetch_json(&url_str).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::Remotive,
                status: ScrapeStatus::Success,
                offers: extract_remotive_json_offers(&body, &self.base_url),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::Remotive,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn remotive(base_url: impl Into<String>, http: HttpScraperClient) -> RemotiveApiScraper {
    RemotiveApiScraper {
        base_url: base_url.into(),
        http,
    }
}

/// Scraper for Arbeitnow's public API (`/api/job-board-api`).
#[derive(Clone)]
pub struct ArbeitnowApiScraper {
    base_url: String,
    http: HttpScraperClient,
}

#[async_trait]
impl JobScraper for ArbeitnowApiScraper {
    fn platform(&self) -> Platform {
        Platform::Arbeitnow
    }

    async fn scrape(&self, query: Option<&str>, _location: Option<&str>) -> ScraperOutcome {
        let base = self.base_url.trim_end_matches('/');
        let url_str = format!("{base}/api/job-board-api");
        match self.http.fetch_json(&url_str).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::Arbeitnow,
                status: ScrapeStatus::Success,
                offers: extract_arbeitnow_json_offers(&body, &self.base_url, query),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::Arbeitnow,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn arbeitnow(base_url: impl Into<String>, http: HttpScraperClient) -> ArbeitnowApiScraper {
    ArbeitnowApiScraper {
        base_url: base_url.into(),
        http,
    }
}

/// Scraper for Jobicy's public API (`/api/v2/remote-jobs`).
#[derive(Clone)]
pub struct JobicyApiScraper {
    base_url: String,
    http: HttpScraperClient,
}

#[async_trait]
impl JobScraper for JobicyApiScraper {
    fn platform(&self) -> Platform {
        Platform::Jobicy
    }

    async fn scrape(&self, query: Option<&str>, _location: Option<&str>) -> ScraperOutcome {
        let base = self.base_url.trim_end_matches('/');
        let mut url_str = format!("{base}/api/v2/remote-jobs");
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("count", "50");
                pairs.append_pair("geo", "france");
                if let Some(tag) = query
                    .and_then(|q| q.split_whitespace().next())
                    .map(str::trim)
                    .filter(|s| s.is_ascii() && s.len() >= 2)
                {
                    pairs.append_pair("tag", tag);
                }
            }
            url_str = parsed.to_string();
        }
        match self.http.fetch_json(&url_str).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::Jobicy,
                status: ScrapeStatus::Success,
                offers: extract_jobicy_json_offers(&body, &self.base_url),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::Jobicy,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn jobicy(base_url: impl Into<String>, http: HttpScraperClient) -> JobicyApiScraper {
    JobicyApiScraper {
        base_url: base_url.into(),
        http,
    }
}

/// Scraper for Adzuna's official French API (`/v1/api/jobs/fr/search/1`).
#[derive(Clone)]
pub struct AdzunaApiScraper {
    base_url: String,
    http: HttpScraperClient,
    creds_repo: Option<Arc<dyn CredentialsRepository>>,
    static_creds: Option<ProviderCredentials>,
}

impl AdzunaApiScraper {
    async fn resolve_creds(&self) -> Option<ProviderCredentials> {
        if let Some(ref c) = self.static_creds {
            return Some(c.clone());
        }
        if let Some(ref repo) = self.creds_repo
            && let Ok(Some(c)) = repo.get_decrypted("adzuna").await
        {
            return Some(c);
        }
        let id = std::env::var("ADZUNA_APP_ID").ok()?;
        let key = std::env::var("ADZUNA_APP_KEY").ok()?;
        if id.trim().is_empty() || key.trim().is_empty() {
            return None;
        }
        Some(ProviderCredentials {
            client_id: id,
            client_secret: key,
        })
    }
}

#[async_trait]
impl JobScraper for AdzunaApiScraper {
    fn platform(&self) -> Platform {
        Platform::Adzuna
    }

    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome {
        let Some(creds) = self.resolve_creds().await else {
            return ScraperOutcome {
                platform: Platform::Adzuna,
                status: ScrapeStatus::Failed,
                offers: Vec::new(),
                error_message: Some("ADZUNA_APP_ID / ADZUNA_APP_KEY not configured".to_string()),
            };
        };

        let base = self.base_url.trim_end_matches('/');
        let mut url_str = format!("{base}/v1/api/jobs/fr/search/1");
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("app_id", creds.client_id.trim());
                pairs.append_pair("app_key", creds.client_secret.trim());
                pairs.append_pair("results_per_page", "50");
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("what", q);
                }
                if let Some(loc) = location.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("where", loc);
                }
            }
            url_str = parsed.to_string();
        }

        match self.http.fetch_json(&url_str).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::Adzuna,
                status: ScrapeStatus::Success,
                offers: extract_adzuna_json_offers(&body, &self.base_url),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::Adzuna,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn adzuna(
    base_url: impl Into<String>,
    http: HttpScraperClient,
    creds_repo: Option<Arc<dyn CredentialsRepository>>,
    static_creds: Option<ProviderCredentials>,
) -> AdzunaApiScraper {
    AdzunaApiScraper {
        base_url: base_url.into(),
        http,
        creds_repo,
        static_creds,
    }
}

type TokenCache = Arc<RwLock<Option<(String, DateTime<Utc>)>>>;

/// France Travail scraper that uses Official `OAuth2` API v2 when connected,
/// falling back cleanly to the public HTML + INSEE scraper otherwise.
#[derive(Clone)]
pub struct FranceTravailHybridScraper {
    fallback: FrenchPlatformScraper,
    http: HttpScraperClient,
    geo: Option<FrenchGeoResolver>,
    creds_repo: Option<Arc<dyn CredentialsRepository>>,
    token_cache: TokenCache,
}

impl FranceTravailHybridScraper {
    pub fn new(
        fallback: FrenchPlatformScraper,
        http: HttpScraperClient,
        geo: Option<FrenchGeoResolver>,
        creds_repo: Option<Arc<dyn CredentialsRepository>>,
    ) -> Self {
        Self {
            fallback,
            http,
            geo,
            creds_repo,
            token_cache: Arc::new(RwLock::new(None)),
        }
    }

    async fn resolve_creds(&self) -> Option<ProviderCredentials> {
        if let Some(ref repo) = self.creds_repo
            && let Ok(Some(c)) = repo.get_decrypted("france_travail").await
        {
            return Some(c);
        }
        let id = std::env::var("FRANCE_TRAVAIL_CLIENT_ID").ok()?;
        let secret = std::env::var("FRANCE_TRAVAIL_CLIENT_SECRET").ok()?;
        if id.trim().is_empty() || secret.trim().is_empty() {
            return None;
        }
        Some(ProviderCredentials {
            client_id: id,
            client_secret: secret,
        })
    }

    async fn get_oauth_token(&self, creds: &ProviderCredentials) -> Result<String, String> {
        let now = Utc::now();
        if let Some((tok, exp)) = self.token_cache.read().await.as_ref()
            && *exp > now + Duration::seconds(30)
        {
            return Ok(tok.clone());
        }
        let (tok, ttl) =
            exchange_france_travail_token(&self.http, &creds.client_id, &creds.client_secret)
                .await
                .map_err(|e| e.to_string())?;
        let exp = now + Duration::seconds(i64::try_from(ttl).unwrap_or(1400));
        *self.token_cache.write().await = Some((tok.clone(), exp));
        Ok(tok)
    }
}

#[async_trait]
impl JobScraper for FranceTravailHybridScraper {
    fn platform(&self) -> Platform {
        Platform::FranceTravail
    }

    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome {
        let Some(creds) = self.resolve_creds().await else {
            return self.fallback.scrape(query, location).await;
        };

        let Ok(token) = self.get_oauth_token(&creds).await else {
            return self.fallback.scrape(query, location).await;
        };

        let insee = if let Some(geo) = &self.geo
            && let Some(loc) = location
        {
            geo.resolve(loc).await.map(|c| c.insee_code)
        } else {
            None
        };

        let mut url_str =
            "https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search".to_string();
        if let Ok(mut parsed) = url::Url::parse(&url_str) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("range", "0-24");
                if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                    pairs.append_pair("motsCles", q);
                }
                if let Some(code) = insee.as_deref() {
                    pairs.append_pair("commune", code);
                    pairs.append_pair("distance", "15");
                }
            }
            url_str = parsed.to_string();
        }

        match self.http.fetch_json_with_bearer(&url_str, &token).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::FranceTravail,
                status: ScrapeStatus::Success,
                offers: extract_france_travail_v2_json_offers(&body),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::FranceTravail,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

async fn exchange_france_travail_token(
    http: &HttpScraperClient,
    client_id: &str,
    client_secret: &str,
) -> Result<(String, u64), DomainError> {
    let url = "https://entreprise.francetravail.fr/connexion/oauth2/access_token?realm=%2Fpartenaire";
    let form = [
        ("grant_type", "client_credentials"),
        ("client_id", client_id.trim()),
        ("client_secret", client_secret.trim()),
        ("scope", "api_offresdemploiv2 o2dsoffre"),
    ];
    match http.post_form_json(url, &form).await {
        FetchResult::Html(body) => {
            let val: Value = serde_json::from_str(&body).map_err(|_| DomainError::InvalidFilter {
                reason: "Invalid OAuth2 response from France Travail".to_string(),
            })?;
            let token = val
                .get("access_token")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| DomainError::InvalidFilter {
                    reason: "France Travail OAuth2 rejected these credentials".to_string(),
                })?;
            let expires_in = val.get("expires_in").and_then(Value::as_u64).unwrap_or(1499);
            Ok((token, expires_in))
        }
        FetchResult::Blocked { reason, .. } => Err(DomainError::InvalidFilter {
            reason: format!("France Travail OAuth2 verification failed: {reason}"),
        }),
    }
}

/// Verifies France Travail `OAuth2` credentials live before persisting them.
pub async fn verify_france_travail_oauth(
    http: &HttpScraperClient,
    client_id: &str,
    client_secret: &str,
) -> Result<(), DomainError> {
    let _ = exchange_france_travail_token(http, client_id, client_secret).await?;
    Ok(())
}

/// Verifies Adzuna API credentials live before persisting them.
pub async fn verify_adzuna_credentials(
    http: &HttpScraperClient,
    app_id: &str,
    app_key: &str,
) -> Result<(), DomainError> {
    let mut parsed = url::Url::parse("https://api.adzuna.com/v1/api/jobs/fr/search/1")
        .map_err(|e| DomainError::InvalidFilter {
            reason: e.to_string(),
        })?;
    parsed
        .query_pairs_mut()
        .append_pair("app_id", app_id.trim())
        .append_pair("app_key", app_key.trim())
        .append_pair("results_per_page", "1");
    match http.fetch_json(parsed.as_str()).await {
        FetchResult::Html(_) => Ok(()),
        FetchResult::Blocked { reason, .. } => Err(DomainError::InvalidFilter {
            reason: format!("Adzuna credentials rejected: {reason}"),
        }),
    }
}

/// Verifies `LinkedIn` `OAuth2` credentials live before persisting them.
pub async fn verify_linkedin_oauth(
    http: &HttpScraperClient,
    client_id: &str,
    client_secret: &str,
) -> Result<(), DomainError> {
    let url = "https://www.linkedin.com/oauth/v2/accessToken";
    let form = [
        ("grant_type", "client_credentials"),
        ("client_id", client_id.trim()),
        ("client_secret", client_secret.trim()),
    ];
    match http.post_form_json(url, &form).await {
        FetchResult::Html(body) => {
            let val: Value = serde_json::from_str(&body).map_err(|_| DomainError::InvalidFilter {
                reason: "Invalid OAuth2 response from LinkedIn".to_string(),
            })?;
            if val.get("access_token").and_then(Value::as_str).is_some() {
                Ok(())
            } else {
                Err(DomainError::InvalidFilter {
                    reason: "LinkedIn OAuth2 rejected these credentials".to_string(),
                })
            }
        }
        FetchResult::Blocked { reason, .. } => Err(DomainError::InvalidFilter {
            reason: format!("LinkedIn OAuth2 verification failed: {reason}"),
        }),
    }
}

/// Scraper for `RemoteOK`'s public API (`/api`).
#[derive(Clone)]
pub struct RemoteOkApiScraper {
    base_url: String,
    http: HttpScraperClient,
}

#[async_trait]
impl JobScraper for RemoteOkApiScraper {
    fn platform(&self) -> Platform {
        Platform::RemoteOk
    }

    async fn scrape(&self, query: Option<&str>, _location: Option<&str>) -> ScraperOutcome {
        let base = self.base_url.trim_end_matches('/');
        let url_str = format!("{base}/api");
        match self.http.fetch_json(&url_str).await {
            FetchResult::Html(body) => ScraperOutcome {
                platform: Platform::RemoteOk,
                status: ScrapeStatus::Success,
                offers: extract_remoteok_json_offers(&body, &self.base_url, query),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: Platform::RemoteOk,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
}

pub fn remote_ok(base_url: impl Into<String>, http: HttpScraperClient) -> RemoteOkApiScraper {
    RemoteOkApiScraper {
        base_url: base_url.into(),
        http,
    }
}
