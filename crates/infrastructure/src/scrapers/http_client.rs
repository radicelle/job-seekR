use std::time::Duration;

use jobseekr_domain::model::scrape::ScrapeStatus;
use reqwest::StatusCode;

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub enum FetchResult {
    Html(String),
    Blocked { status: ScrapeStatus, reason: String },
}

/// Bounded HTTP client for scraping French pure-player job platforms ethically.
#[derive(Clone)]
pub struct HttpScraperClient {
    client: reqwest::Client,
}

impl HttpScraperClient {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::limited(4))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self { client }
    }

    pub async fn fetch_html(&self, url: &str) -> FetchResult {
        self.fetch_with_accept(
            url,
            "text/html,application/xhtml+xml,application/json;q=0.9",
            None,
        )
        .await
    }

    pub async fn fetch_json(&self, url: &str) -> FetchResult {
        self.fetch_with_accept(url, "application/json", None).await
    }

    pub async fn fetch_json_with_bearer(&self, url: &str, token: &str) -> FetchResult {
        self.fetch_with_accept(url, "application/json", Some(token))
            .await
    }

    pub async fn post_form_json(&self, url: &str, form: &[(&str, &str)]) -> FetchResult {
        let resp = match self
            .client
            .post(url)
            .header("Accept", "application/json")
            .form(form)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return FetchResult::Blocked {
                    status: ScrapeStatus::Failed,
                    reason: format!("request error: {e}"),
                };
            }
        };
        Self::read_response(resp).await
    }

    async fn fetch_with_accept(
        &self,
        url: &str,
        accept: &str,
        bearer: Option<&str>,
    ) -> FetchResult {
        let mut req = self
            .client
            .get(url)
            .header("Accept", accept)
            .header("Accept-Language", "fr-FR,fr;q=0.9,en;q=0.7");
        if let Some(token) = bearer {
            req = req.bearer_auth(token);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                return FetchResult::Blocked {
                    status: ScrapeStatus::Failed,
                    reason: format!("request error: {e}"),
                };
            }
        };
        Self::read_response(resp).await
    }

    async fn read_response(resp: reqwest::Response) -> FetchResult {

        let status = resp.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return FetchResult::Blocked {
                status: ScrapeStatus::RateLimited,
                reason: "HTTP 429 Too Many Requests".to_string(),
            };
        }
        if status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED {
            return FetchResult::Blocked {
                status: ScrapeStatus::Blocked,
                reason: format!("HTTP {status} access denied / anti-bot gate"),
            };
        }
        if !status.is_success() {
            return FetchResult::Blocked {
                status: ScrapeStatus::Failed,
                reason: format!("HTTP {status}"),
            };
        }

        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return FetchResult::Blocked {
                    status: ScrapeStatus::Failed,
                    reason: format!("body read error: {e}"),
                };
            }
        };

        let slice = if bytes.len() > MAX_BODY_BYTES {
            &bytes[..MAX_BODY_BYTES]
        } else {
            &bytes
        };

        let text = String::from_utf8_lossy(slice).into_owned();
        if looks_like_bot_challenge(&text) {
            return FetchResult::Blocked {
                status: ScrapeStatus::Blocked,
                reason: "anti-bot challenge detected".to_string(),
            };
        }

        FetchResult::Html(text)
    }
}

impl Default for HttpScraperClient {
    fn default() -> Self {
        Self::new()
    }
}

fn looks_like_bot_challenge(html: &str) -> bool {
    let sample = &html[..html.len().min(4096)];
    let lower = sample.to_ascii_lowercase();
    lower.contains("cf-turnstile")
        || lower.contains("cf-challenge")
        || lower.contains("g-recaptcha")
        || lower.contains("datadome")
}
