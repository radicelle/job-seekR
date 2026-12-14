use std::sync::Arc;

use jobseekr_application::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
use jobseekr_domain::ports::CredentialsRepository;
use jobseekr_infrastructure::scrapers::http_client::HttpScraperClient;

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
