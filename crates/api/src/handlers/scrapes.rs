use axum::Json;
use axum::extract::{Query, State};
use jobseekr_domain::model::scrape::{PlatformStatus, ScrapeRun, ScrapeTriggerReport, SearchCriterion};

use crate::dto::{HistoryParams, ScrapeRequest, SeedResponse};
use crate::error::AppError;
use crate::state::AppState;

/// List all French pure-player platforms with live counts and latest scrape status
#[utoipa::path(
    get,
    path = "/api/v1/platforms",
    tag = "Platforms",
    responses((status = 200, description = "Platform statuses", body = Vec<PlatformStatus>))
)]
pub(crate) async fn list_platforms(
    State(state): State<AppState>,
) -> Result<Json<Vec<PlatformStatus>>, AppError> {
    Ok(Json(state.list_platforms.execute().await?))
}

fn expand_scrape_criteria(req: ScrapeRequest) -> Vec<SearchCriterion> {
    if let Some(list) = req.criteria
        && !list.is_empty()
    {
        return list;
    }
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
        return loc_parts
            .into_iter()
            .map(|loc| SearchCriterion {
                platforms: platforms.clone(),
                query: req.query.clone(),
                location: Some(loc),
            })
            .collect();
    }
    vec![SearchCriterion {
        platforms,
        query: req.query,
        location: req.location,
    }]
}

/// Trigger scraping across selected or all French pure-player platforms
#[utoipa::path(
    post,
    path = "/api/v1/scrapes",
    tag = "Platforms",
    request_body = ScrapeRequest,
    responses((status = 200, description = "Scrape execution report", body = ScrapeTriggerReport))
)]
pub(crate) async fn trigger_scrape(
    State(state): State<AppState>,
    Json(req): Json<ScrapeRequest>,
) -> Result<Json<ScrapeTriggerReport>, AppError> {
    let ttl_days = req.ttl_days;
    let criteria = expand_scrape_criteria(req);
    let report = state
        .scrape_platforms
        .execute_batch(criteria, ttl_days)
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
pub(crate) async fn list_scrapes(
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
pub(crate) async fn seed_demo(
    State(state): State<AppState>,
) -> Result<Json<SeedResponse>, AppError> {
    let upserted = state.seed_demo.execute().await?;
    Ok(Json(SeedResponse { upserted }))
}
