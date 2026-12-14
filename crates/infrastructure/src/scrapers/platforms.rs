use async_trait::async_trait;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::ScrapeStatus;
use jobseekr_domain::ports::{JobScraper, ScraperOutcome};

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{
    extract_freework_json_offers, extract_jobs_from_html, extract_linkedin_guest_cards,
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
                let loc = location
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("France");
                pairs.append_pair("location", loc);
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
