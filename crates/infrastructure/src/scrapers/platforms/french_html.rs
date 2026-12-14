use async_trait::async_trait;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::ScrapeStatus;
use jobseekr_domain::ports::{JobScraper, ScraperOutcome};

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::extract_jobs_from_html;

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
        let url = self.build_search_url(query, resolved_loc.as_deref().or(location));
        match self.http.fetch_html(&url).await {
            FetchResult::Html(html) => ScraperOutcome {
                platform: self.config.platform,
                status: ScrapeStatus::Success,
                offers: extract_jobs_from_html(
                    &html,
                    self.config.platform,
                    &self.config.base_url,
                    self.config.card_selector,
                ),
                error_message: None,
            },
            FetchResult::Blocked { status, reason } => ScraperOutcome {
                platform: self.config.platform,
                status,
                offers: Vec::new(),
                error_message: Some(reason),
            },
        }
    }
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
