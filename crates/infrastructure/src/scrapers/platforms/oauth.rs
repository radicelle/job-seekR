use jobseekr_domain::errors::DomainError;
use serde_json::Value;

use crate::scrapers::http_client::{FetchResult, HttpScraperClient};

pub(super) async fn exchange_france_travail_token(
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
