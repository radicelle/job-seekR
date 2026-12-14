mod dto;
mod error;
mod handlers;
mod state;

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::{Json, Router};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use utoipa_scalar::{Scalar, Servable};

pub use dto::{
    ApiErrorResponse, ConnectIntegrationRequest, HealthResponse, HistoryParams,
    JobSearchQueryParams, ScrapeRequest, SeedResponse,
};
pub use state::AppState;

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

/// Builds the Axum router and the synchronized code-first `OpenAPI` 3.1 specification.
pub fn build_router(state: AppState) -> (Router, utoipa::openapi::OpenApi) {
    let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(handlers::jobs::health))
        .routes(routes!(handlers::jobs::domain_metadata))
        .routes(routes!(handlers::jobs::list_jobs))
        .routes(routes!(handlers::jobs::search_jobs_post))
        .routes(routes!(handlers::jobs::get_job))
        .routes(routes!(handlers::scrapes::list_platforms))
        .routes(routes!(
            handlers::scrapes::trigger_scrape,
            handlers::scrapes::list_scrapes
        ))
        .routes(routes!(
            handlers::integrations::list_integrations,
            handlers::integrations::connect_integration
        ))
        .routes(routes!(handlers::integrations::disconnect_integration))
        .routes(routes!(handlers::scrapes::seed_demo))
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
