use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use jobseekr_api::{AppState, build_router};
use jobseekr_application::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
use jobseekr_domain::model::facets::JobSearchResponse;
use jobseekr_domain::model::filter::JobFilter;
use jobseekr_domain::model::platform::Platform;
use jobseekr_infrastructure::persistence::in_memory::{
    InMemoryJobRepository, InMemoryScrapeRunRepository,
};
use serde_json::Value;
use tower::ServiceExt;

fn test_app() -> axum::Router {
    let job_repo = Arc::new(InMemoryJobRepository::new());
    let run_repo = Arc::new(InMemoryScrapeRunRepository::new());
    let state = AppState {
        search_jobs: SearchJobsUseCase::new(Arc::clone(&job_repo) as _),
        get_job: GetJobUseCase::new(Arc::clone(&job_repo) as _),
        scrape_platforms: ScrapePlatformsUseCase::new(
            Arc::clone(&job_repo) as _,
            Arc::clone(&run_repo) as _,
            Vec::new(),
        ),
        list_platforms: ListPlatformsUseCase::new(Arc::clone(&job_repo) as _, Arc::clone(&run_repo) as _),
        scrape_history: GetScrapeHistoryUseCase::new(run_repo),
        seed_demo: SeedDemoJobsUseCase::new(job_repo),
    };
    let (router, _) = build_router(state);
    router
}

#[tokio::test]
async fn openapi_3_1_spec_is_served_from_code() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api-docs/openapi.json")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    let spec: Value = serde_json::from_slice(&bytes).expect("valid json");

    let version = spec["openapi"].as_str().expect("openapi field");
    assert!(version.starts_with("3.1"), "expected OpenAPI 3.1, got {version}");
    assert!(spec["paths"]["/api/v1/jobs"].is_object());
    assert!(spec["paths"]["/api/v1/jobs/search"].is_object());
    assert!(spec["paths"]["/api/v1/platforms"].is_object());
    assert!(spec["paths"]["/api/v1/scrapes"].is_object());
}

#[tokio::test]
async fn seed_and_search_jobs_via_oneshot() {
    let app = test_app();

    let seed_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/demo/seed")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(seed_resp.status(), StatusCode::OK);

    let filter = JobFilter {
        query: Some("Rust".to_string()),
        platforms: vec![Platform::WelcomeToTheJungle, Platform::FreeWork],
        ..Default::default()
    };

    let search_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/jobs/search")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&filter).expect("json")))
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(search_resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(search_resp.into_body(), usize::MAX)
        .await
        .expect("body");
    let result: JobSearchResponse = serde_json::from_slice(&body).expect("search response");
    assert_eq!(result.total, 2);
}

#[tokio::test]
async fn invalid_filter_returns_400_bad_request() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/jobs?page=0")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn parallel_criteria_scrape_attaches_search_id_and_ttl() {
    let app = test_app();

    let scrape_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/scrapes")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"criteria":[{"query":"rust","location":"Paris"},{"query":"python","location":"Lyon"}],"ttl_days":14}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(scrape_resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(scrape_resp.into_body(), usize::MAX)
        .await
        .expect("body");
    let report: Value = serde_json::from_slice(&body).expect("json");
    assert!(report["search_id"].as_str().is_some());
    assert!(report["expires_at"].as_str().is_some());
}
