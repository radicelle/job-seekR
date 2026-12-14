use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::scrape::{IntegrationStatus, ProviderCredentials};
use jobseekr_infrastructure::scrapers::platforms::{
    verify_adzuna_credentials, verify_france_travail_oauth, verify_linkedin_oauth,
};

use crate::dto::{ApiErrorResponse, ConnectIntegrationRequest};
use crate::error::AppError;
use crate::state::AppState;

/// List supported `OAuth2` / API integrations with masked status (never exposes secrets)
#[utoipa::path(
    get,
    path = "/api/v1/integrations",
    tag = "Platforms",
    responses((status = 200, description = "Integration statuses", body = Vec<IntegrationStatus>))
)]
pub(crate) async fn list_integrations(
    State(state): State<AppState>,
) -> Result<Json<Vec<IntegrationStatus>>, AppError> {
    Ok(Json(state.creds_repo.list_statuses().await?))
}

async fn verify_provider_credentials(
    state: &AppState,
    provider: &str,
    client_id: &str,
    client_secret: &str,
) -> Result<(), AppError> {
    match provider {
        "france_travail" => {
            verify_france_travail_oauth(&state.http_client, client_id, client_secret).await?;
        }
        "adzuna" => {
            verify_adzuna_credentials(&state.http_client, client_id, client_secret).await?;
        }
        "linkedin" => {
            verify_linkedin_oauth(&state.http_client, client_id, client_secret).await?;
        }
        other => {
            return Err(AppError(DomainError::UnknownPlatform {
                slug: other.to_string(),
            }));
        }
    }
    Ok(())
}

/// Verify and store encrypted `OAuth2` / API credentials (write-only)
#[utoipa::path(
    post,
    path = "/api/v1/integrations",
    tag = "Platforms",
    request_body = ConnectIntegrationRequest,
    responses(
        (status = 200, description = "Integration connected", body = IntegrationStatus),
        (status = 400, description = "Invalid credentials", body = ApiErrorResponse)
    )
)]
pub(crate) async fn connect_integration(
    State(state): State<AppState>,
    Json(req): Json<ConnectIntegrationRequest>,
) -> Result<Json<IntegrationStatus>, AppError> {
    let provider = req.provider.trim().to_ascii_lowercase();
    let client_id = req.client_id.trim().to_string();
    let client_secret = req.client_secret.trim().to_string();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err(AppError(DomainError::EmptyField {
            field: "client_id / client_secret",
        }));
    }
    if !req.skip_verify {
        verify_provider_credentials(&state, &provider, &client_id, &client_secret).await?;
    }
    let status = state
        .creds_repo
        .upsert(
            &provider,
            &ProviderCredentials {
                client_id,
                client_secret,
            },
        )
        .await?;
    Ok(Json(status))
}

/// Disconnect and delete stored credentials for a provider
#[utoipa::path(
    delete,
    path = "/api/v1/integrations/{provider}",
    tag = "Platforms",
    params(("provider" = String, Path, description = "Provider slug (`france_travail`, `adzuna`, or `linkedin`)")),
    responses((status = 204, description = "Integration disconnected"))
)]
pub(crate) async fn disconnect_integration(
    State(state): State<AppState>,
    Path(provider): Path<String>,
) -> Result<StatusCode, AppError> {
    state
        .creds_repo
        .delete(&provider.trim().to_ascii_lowercase())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
