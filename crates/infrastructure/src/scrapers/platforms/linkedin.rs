use async_trait::async_trait;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::ScrapeStatus;
use jobseekr_domain::ports::{JobScraper, ScraperOutcome};

use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{extract_jobs_from_html, extract_linkedin_guest_cards};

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
                let is_remote = raw_loc.is_some_and(|l| {
                    l.eq_ignore_ascii_case("remote")
                        || l.eq_ignore_ascii_case("télétravail")
                        || l.eq_ignore_ascii_case("teletravail")
                });
                pairs.append_pair("location", if is_remote { "France" } else { raw_loc.unwrap_or("France") });
                if is_remote {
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

pub fn linkedin(base_url: impl Into<String>, http: HttpScraperClient) -> LinkedInScraper {
    LinkedInScraper::new(base_url, http)
}
