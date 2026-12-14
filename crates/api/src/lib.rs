use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use jobseekr_application::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::facets::{DomainMetadata, JobSearchResponse};
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{ContractType, ExperienceLevel, JobId, JobOffer, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{
    IntegrationStatus, PlatformStatus, ProviderCredentials, ScrapeRun, ScrapeTriggerReport,
    SearchCriterion,
};
use jobseekr_domain::ports::CredentialsRepository;
use jobseekr_infrastructure::scrapers::http_client::HttpScraperClient;
use jobseekr_infrastructure::scrapers::platforms::{
    verify_adzuna_credentials, verify_france_travail_oauth, verify_linkedin_oauth,
};
use serde::{Deserialize, Serialize};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use utoipa::{IntoParams, OpenApi, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use utoipa_scalar::{Scalar, Servable};
use uuid::Uuid;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub search_jobs: SearchJobsUseCase,
    pub get_job: GetJobUseCase,
    pub scrape_platforms: ScrapePlatformsUseCase,
    pub list_platforms: ListPlatformsUseCase,
    pub scrape_history: GetScrapeHistoryUseCase,
    pub seed_demo: SeedDemoJobsUseCase,
    pub creds_repo: Arc<dyn CredentialsRepository>,
    pub http_client: HttpScraperClient,
}

/// Code-first `OpenAPI` 3.1 specification derived directly from Rust handlers & DDD types.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "job-seekR API",
        version = "0.1.0",
        description = "High-performance French pure-player job aggregator API (Rust DDD + PostgreSQL + WebAssembly)",
        license(name = "MIT")
    ),
    tags(
        (name = "Health", description = "Service readiness and domain metadata"),
        (name = "Jobs", description = "Search and inspect normalized French job offers"),
        (name = "Platforms", description = "French pure-player job boards & scraping orchestration")
    )
)]
pub struct ApiDoc;

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub platforms_supported: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorResponse {
    pub error: String,
    pub code: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct JobSearchQueryParams {
    pub q: Option<String>,
    /// Comma-separated platform slugs (e.g. `welcome_to_the_jungle,free_work`)
    pub platforms: Option<String>,
    /// Comma-separated contract types (`cdi,cdd,freelance,internship,apprenticeship`)
    pub contract_types: Option<String>,
    /// Comma-separated remote policies (`full_remote,hybrid,on_site`)
    pub remote_policies: Option<String>,
    /// Comma-separated experience levels (`junior,mid,senior,lead,executive`)
    pub experience_levels: Option<String>,
    pub min_salary_eur: Option<u32>,
    pub max_salary_eur: Option<u32>,
    pub location: Option<String>,
    /// Comma-separated skills
    pub skills: Option<String>,
    pub posted_within_days: Option<u16>,
    pub search_id: Option<Uuid>,
    pub sort_by: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ScrapeRequest {
    pub platforms: Option<Vec<Platform>>,
    pub query: Option<String>,
    pub location: Option<String>,
    #[serde(default)]
    pub criteria: Option<Vec<SearchCriterion>>,
    pub ttl_days: Option<u32>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct HistoryParams {
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeedResponse {
    pub upserted: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConnectIntegrationRequest {
    pub provider: String,
    pub client_id: String,
    pub client_secret: String,
    #[serde(default)]
    pub skip_verify: bool,
}

struct AppError(DomainError);

impl From<DomainError> for AppError {
    fn from(value: DomainError) -> Self {
        Self(value)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            DomainError::InvalidFilter { .. }
            | DomainError::InvalidSalaryRange { .. }
            | DomainError::EmptyField { .. }
            | DomainError::UnknownPlatform { .. } => (StatusCode::BAD_REQUEST, "invalid_request"),
            DomainError::JobNotFound { .. } => (StatusCode::NOT_FOUND, "not_found"),
            DomainError::Repository { .. } | DomainError::Scraper { .. } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        };
        let body = ApiErrorResponse {
            error: self.0.to_string(),
            code: code.to_string(),
        };
        (status, Json(body)).into_response()
    }
}

fn parse_csv<T: FromStr>(raw: Option<String>) -> Vec<T> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| T::from_str(s).ok())
        .collect()
}

/// Service health check
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "Health",
    responses((status = 200, description = "Service is healthy", body = HealthResponse))
)]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platforms_supported: Platform::all().len(),
    })
}

/// Expose static DDD domain metadata (platforms, contracts, remote policies, experience levels)
#[utoipa::path(
    get,
    path = "/api/v1/domain/metadata",
    tag = "Health",
    responses((status = 200, description = "Domain metadata", body = DomainMetadata))
)]
async fn domain_metadata() -> Json<DomainMetadata> {
    Json(DomainMetadata::current())
}

/// Search jobs via query parameters
#[utoipa::path(
    get,
    path = "/api/v1/jobs",
    tag = "Jobs",
    params(JobSearchQueryParams),
    responses(
        (status = 200, description = "Paginated matching job offers", body = JobSearchResponse),
        (status = 400, description = "Invalid filter", body = ApiErrorResponse)
    )
)]
async fn list_jobs(
    State(state): State<AppState>,
    Query(params): Query<JobSearchQueryParams>,
) -> Result<Json<JobSearchResponse>, AppError> {
    let sort_by = match params.sort_by.as_deref() {
        Some("newest") => SortBy::Newest,
        Some("salary_desc") => SortBy::SalaryDesc,
        _ => SortBy::Relevance,
    };

    let filter = JobFilter {
        query: params.q,
        platforms: parse_csv::<Platform>(params.platforms),
        contract_types: parse_csv::<ContractType>(params.contract_types),
        remote_policies: parse_csv::<RemotePolicy>(params.remote_policies),
        experience_levels: parse_csv::<ExperienceLevel>(params.experience_levels),
        min_salary_eur: params.min_salary_eur,
        max_salary_eur: params.max_salary_eur,
        location: params.location,
        skills: params
            .skills
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        posted_within_days: params.posted_within_days,
        search_id: params.search_id,
        sort_by,
        page: params.page.unwrap_or(1),
        page_size: params.page_size.unwrap_or(24),
    };

    let res = state.search_jobs.execute(&filter).await?;
    Ok(Json(res))
}

/// Search jobs via structured JSON `JobFilter`
#[utoipa::path(
    post,
    path = "/api/v1/jobs/search",
    tag = "Jobs",
    request_body = JobFilter,
    responses(
        (status = 200, description = "Paginated matching job offers", body = JobSearchResponse),
        (status = 400, description = "Invalid filter", body = ApiErrorResponse)
    )
)]
async fn search_jobs_post(
    State(state): State<AppState>,
    Json(filter): Json<JobFilter>,
) -> Result<Json<JobSearchResponse>, AppError> {
    let res = state.search_jobs.execute(&filter).await?;
    Ok(Json(res))
}

/// Get a single job offer by UUID
#[utoipa::path(
    get,
    path = "/api/v1/jobs/{id}",
    tag = "Jobs",
    params(("id" = Uuid, Path, description = "JobOffer UUID")),
    responses(
        (status = 200, description = "Job offer details", body = JobOffer),
        (status = 404, description = "Job offer not found", body = ApiErrorResponse)
    )
)]
async fn get_job(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<JobOffer>, AppError> {
    let job = state.get_job.execute(JobId(id)).await?;
    Ok(Json(job))
}

/// List all French pure-player platforms with live counts and latest scrape status
#[utoipa::path(
    get,
    path = "/api/v1/platforms",
    tag = "Platforms",
    responses((status = 200, description = "Platform statuses", body = Vec<PlatformStatus>))
)]
async fn list_platforms(
    State(state): State<AppState>,
) -> Result<Json<Vec<PlatformStatus>>, AppError> {
    let statuses = state.list_platforms.execute().await?;
    Ok(Json(statuses))
}

/// Trigger scraping across selected or all French pure-player platforms
#[utoipa::path(
    post,
    path = "/api/v1/scrapes",
    tag = "Platforms",
    request_body = ScrapeRequest,
    responses((status = 200, description = "Scrape execution report", body = ScrapeTriggerReport))
)]
async fn trigger_scrape(
    State(state): State<AppState>,
    Json(req): Json<ScrapeRequest>,
) -> Result<Json<ScrapeTriggerReport>, AppError> {
    let criteria = match req.criteria {
        Some(list) if !list.is_empty() => list,
        _ => {
            let platforms = req.platforms.unwrap_or_default();
            let loc_parts: Vec<String> = req
                .location
                .as_deref()
                .unwrap_or("")
                .split([',', ';', '|'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            if loc_parts.len() > 1 {
                loc_parts
                    .into_iter()
                    .map(|loc| SearchCriterion {
                        platforms: platforms.clone(),
                        query: req.query.clone(),
                        location: Some(loc),
                    })
                    .collect()
            } else {
                vec![SearchCriterion {
                    platforms,
                    query: req.query,
                    location: req.location,
                }]
            }
        }
    };

    let report = state
        .scrape_platforms
        .execute_batch(criteria, req.ttl_days)
        .await?;
    Ok(Json(report))
}

/// List recent scrape audit runs
#[utoipa::path(
    get,
    path = "/api/v1/scrapes",
    tag = "Platforms",
    params(HistoryParams),
    responses((status = 200, description = "Recent scrape runs", body = Vec<ScrapeRun>))
)]
async fn list_scrapes(
    State(state): State<AppState>,
    Query(params): Query<HistoryParams>,
) -> Result<Json<Vec<ScrapeRun>>, AppError> {
    let runs = state
        .scrape_history
        .execute(params.limit.unwrap_or(20))
        .await?;
    Ok(Json(runs))
}

/// Seed curated French demo job offers (useful for offline exploration)
#[utoipa::path(
    post,
    path = "/api/v1/demo/seed",
    tag = "Platforms",
    responses((status = 200, description = "Demo jobs seeded", body = SeedResponse))
)]
async fn seed_demo(State(state): State<AppState>) -> Result<Json<SeedResponse>, AppError> {
    let upserted = state.seed_demo.execute().await?;
    Ok(Json(SeedResponse { upserted }))
}

/// List supported `OAuth2` / API integrations with masked status (never exposes secrets)
#[utoipa::path(
    get,
    path = "/api/v1/integrations",
    tag = "Platforms",
    responses((status = 200, description = "Integration statuses", body = Vec<IntegrationStatus>))
)]
async fn list_integrations(
    State(state): State<AppState>,
) -> Result<Json<Vec<IntegrationStatus>>, AppError> {
    let items = state.creds_repo.list_statuses().await?;
    Ok(Json(items))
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
async fn connect_integration(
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
        match provider.as_str() {
            "france_travail" => {
                verify_france_travail_oauth(&state.http_client, &client_id, &client_secret).await?;
            }
            "adzuna" => {
                verify_adzuna_credentials(&state.http_client, &client_id, &client_secret).await?;
            }
            "linkedin" => {
                verify_linkedin_oauth(&state.http_client, &client_id, &client_secret).await?;
            }
            other => {
                return Err(AppError(DomainError::UnknownPlatform {
                    slug: other.to_string(),
                }));
            }
        }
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
    params(("provider" = String, Path, description = "Provider slug (`france_travail` or `adzuna`)")),
    responses((status = 204, description = "Integration disconnected"))
)]
async fn disconnect_integration(
    State(state): State<AppState>,
    Path(provider): Path<String>,
) -> Result<StatusCode, AppError> {
    state
        .creds_repo
        .delete(&provider.trim().to_ascii_lowercase())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Builds the Axum router and the synchronized code-first `OpenAPI` 3.1 specification.
pub fn build_router(state: AppState) -> (Router, utoipa::openapi::OpenApi) {
    let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health))
        .routes(routes!(domain_metadata))
        .routes(routes!(list_jobs))
        .routes(routes!(search_jobs_post))
        .routes(routes!(get_job))
        .routes(routes!(list_platforms))
        .routes(routes!(trigger_scrape, list_scrapes))
        .routes(routes!(list_integrations, connect_integration))
        .routes(routes!(disconnect_integration))
        .routes(routes!(seed_demo))
        .with_state(state)
        .split_for_parts();

    let openapi_json = Arc::new(api.clone());

    let app = router
        .route(
            "/api-docs/openapi.json",
            axum::routing::get(move || {
                let spec = Arc::clone(&openapi_json);
                async move { Json((*spec).clone()) }
            }),
        )
        .merge(Scalar::with_url("/docs", api.clone()))
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(TraceLayer::new_for_http());

    (app, api)
}
