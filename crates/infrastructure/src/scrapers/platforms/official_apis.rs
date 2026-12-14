use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{ProviderCredentials, ScrapeStatus};
use jobseekr_domain::ports::{CredentialsRepository, JobScraper, ScraperOutcome};
use tokio::sync::RwLock;

use super::french_html::FrenchPlatformScraper;
use super::oauth::exchange_france_travail_token;
use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{extract_adzuna_json_offers, extract_france_travail_v2_json_offers};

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
        env_creds("ADZUNA_APP_ID", "ADZUNA_APP_KEY")
    }

    fn build_url(&self, creds: &ProviderCredentials, query: Option<&str>, location: Option<&str>) -> String {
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
        url_str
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
        let url_str = self.build_url(&creds, query, location);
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
        env_creds("FRANCE_TRAVAIL_CLIENT_ID", "FRANCE_TRAVAIL_CLIENT_SECRET")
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
        let insee = match (&self.geo, location) {
            (Some(geo), Some(loc)) => geo.resolve(loc).await.map(|c| c.insee_code),
            _ => None,
        };
        let url_str = build_ft_v2_search_url(query, insee.as_deref());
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

fn build_ft_v2_search_url(query: Option<&str>, insee: Option<&str>) -> String {
    let mut url_str =
        "https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search".to_string();
    if let Ok(mut parsed) = url::Url::parse(&url_str) {
        {
            let mut pairs = parsed.query_pairs_mut();
            pairs.append_pair("range", "0-24");
            if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
                pairs.append_pair("motsCles", q);
            }
            if let Some(code) = insee {
                pairs.append_pair("commune", code);
                pairs.append_pair("distance", "15");
            }
        }
        url_str = parsed.to_string();
    }
    url_str
}

fn env_creds(id_var: &str, secret_var: &str) -> Option<ProviderCredentials> {
    let client_id = std::env::var(id_var).ok()?;
    let client_secret = std::env::var(secret_var).ok()?;
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return None;
    }
    Some(ProviderCredentials {
        client_id,
        client_secret,
    })
}
