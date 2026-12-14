use async_trait::async_trait;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::ScrapeStatus;
use jobseekr_domain::ports::{JobScraper, ScraperOutcome};

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{extract_freework_json_offers, extract_jobs_from_html};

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
                    offers = extract_jobs_from_html(&body, Platform::FreeWork, &self.base_url, "article");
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

pub fn freework(base_url: impl Into<String>, http: HttpScraperClient) -> FreeWorkApiScraper {
    FreeWorkApiScraper::new(base_url, http)
}
