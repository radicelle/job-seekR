use axum::Json;
use axum::extract::{Path, Query, State};
use jobseekr_domain::model::facets::{DomainMetadata, JobSearchResponse};
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{ContractType, ExperienceLevel, JobId, JobOffer, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use uuid::Uuid;

use crate::dto::{ApiErrorResponse, HealthResponse, JobSearchQueryParams, parse_csv};
use crate::error::AppError;
use crate::state::AppState;

/// Service health check
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "Health",
    responses((status = 200, description = "Service is healthy", body = HealthResponse))
)]
pub(crate) async fn health() -> Json<HealthResponse> {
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
pub(crate) async fn domain_metadata() -> Json<DomainMetadata> {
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
pub(crate) async fn list_jobs(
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
        skills: parse_csv::<String>(params.skills),
        posted_within_days: params.posted_within_days,
        search_id: params.search_id,
        sort_by,
        page: params.page.unwrap_or(1),
        page_size: params.page_size.unwrap_or(24),
    };
    Ok(Json(state.search_jobs.execute(&filter).await?))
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
pub(crate) async fn search_jobs_post(
    State(state): State<AppState>,
    Json(filter): Json<JobFilter>,
) -> Result<Json<JobSearchResponse>, AppError> {
    Ok(Json(state.search_jobs.execute(&filter).await?))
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
pub(crate) async fn get_job(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<JobOffer>, AppError> {
    Ok(Json(state.get_job.execute(JobId(id)).await?))
}
