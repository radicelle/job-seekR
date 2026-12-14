use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use jobseekr_api::{AppState, build_router};
use jobseekr_application::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
use jobseekr_domain::ports::{JobRepository, ScrapeRunRepository};
use jobseekr_infrastructure::persistence::in_memory::{
    InMemoryJobRepository, InMemoryScrapeRunRepository,
};
use jobseekr_infrastructure::persistence::postgres::{PgJobRepository, PgScrapeRunRepository};
use jobseekr_infrastructure::scrapers::registry::default_scrapers;
use sqlx::postgres::PgPoolOptions;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--export-openapi" {
        let out_path = &args[2];
        let mem_jobs = Arc::new(InMemoryJobRepository::new());
        let mem_runs = Arc::new(InMemoryScrapeRunRepository::new());
        let state = build_app_state(mem_jobs, mem_runs);
        let (_, api) = build_router(state);
        let json = serde_json::to_string_pretty(&api)?;
        std::fs::write(out_path, json)?;
        info!(path = %out_path, "Exported OpenAPI 3.1 specification");
        return Ok(());
    }

    let (job_repo, run_repo): (Arc<dyn JobRepository>, Arc<dyn ScrapeRunRepository>) =
        if let Ok(database_url) = std::env::var("DATABASE_URL") {
            let pool = PgPoolOptions::new()
                .max_connections(16)
                .acquire_timeout(Duration::from_secs(5))
                .connect(&database_url)
                .await?;
            let pg_jobs = PgJobRepository::new(pool.clone());
            pg_jobs.run_migrations().await?;
            info!("Connected to PostgreSQL and applied migrations");
            (Arc::new(pg_jobs), Arc::new(PgScrapeRunRepository::new(pool)))
        } else {
            warn!("DATABASE_URL not set; running with in-memory repositories");
            (
                Arc::new(InMemoryJobRepository::new()),
                Arc::new(InMemoryScrapeRunRepository::new()),
            )
        };

    let state = build_app_state(job_repo, run_repo);

    if std::env::var("SEED_DEMO_ON_START").as_deref() == Ok("1") {
        let count = state.seed_demo.execute().await?;
        info!(count, "Seeded demo French job offers");
    }

    if let Ok(secs_str) = std::env::var("SCRAPE_INTERVAL_SECS")
        && let Ok(secs) = secs_str.parse::<u64>()
        && secs > 0
    {
        let scraper_uc = state.scrape_platforms.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(secs));
            loop {
                interval.tick().await;
                if let Err(err) = scraper_uc.execute(None, None, None).await {
                    warn!(%err, "scheduled scrape cycle failed");
                }
            }
        });
    }

    let (app, _) = build_router(state);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!(%addr, "job-seekR API listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

fn build_app_state(
    job_repo: Arc<dyn JobRepository>,
    run_repo: Arc<dyn ScrapeRunRepository>,
) -> AppState {
    let scrapers = default_scrapers();
    AppState {
        search_jobs: SearchJobsUseCase::new(Arc::clone(&job_repo)),
        get_job: GetJobUseCase::new(Arc::clone(&job_repo)),
        scrape_platforms: ScrapePlatformsUseCase::new(
            Arc::clone(&job_repo),
            Arc::clone(&run_repo),
            scrapers,
        ),
        list_platforms: ListPlatformsUseCase::new(Arc::clone(&job_repo), Arc::clone(&run_repo)),
        scrape_history: GetScrapeHistoryUseCase::new(run_repo),
        seed_demo: SeedDemoJobsUseCase::new(job_repo),
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received");
}
