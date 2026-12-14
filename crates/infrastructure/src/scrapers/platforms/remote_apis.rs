use async_trait::async_trait;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::ScrapeStatus;
use jobseekr_domain::ports::{JobScraper, ScraperOutcome};

use crate::scrapers::http_client::{FetchResult, HttpScraperClient};
use crate::scrapers::json_ld::{
    extract_arbeitnow_json_offers, extract_jobicy_json_offers, extract_remoteok_json_offers,
    extract_remotive_json_offers,
};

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
