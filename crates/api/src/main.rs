use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use jobseekr_api::{AppState, build_router};
use jobseekr_application::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
use jobseekr_domain::ports::{CredentialsRepository, JobRepository, ScrapeRunRepository};
use jobseekr_infrastructure::persistence::in_memory::{
    InMemoryCredentialsRepository, InMemoryJobRepository, InMemoryScrapeRunRepository,
};
use jobseekr_infrastructure::persistence::postgres::{
    PgCredentialsRepository, PgJobRepository, PgScrapeRunRepository,
};
use jobseekr_infrastructure::scrapers::http_client::HttpScraperClient;
use jobseekr_infrastructure::scrapers::registry::default_scrapers_with_creds;
use jobseekr_infrastructure::security::vault::CredentialVault;
use sqlx::postgres::PgPoolOptions;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

type RepoTriple = (
    Arc<dyn JobRepository>,
    Arc<dyn ScrapeRunRepository>,
    Arc<dyn CredentialsRepository>,
);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--export-openapi" {
        return export_openapi(&args[2]);
    }

    let (job_repo, run_repo, creds_repo) = init_repositories().await?;
    let state = build_app_state(job_repo, run_repo, creds_repo);

    if std::env::var("SEED_DEMO_ON_START").as_deref() == Ok("1") {
        let count = state.seed_demo.execute().await?;
        info!(count, "Seeded demo French job offers");
    }
    spawn_scheduled_scrape(&state);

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

fn export_openapi(out_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let state = build_app_state(
        Arc::new(InMemoryJobRepository::new()),
        Arc::new(InMemoryScrapeRunRepository::new()),
        Arc::new(InMemoryCredentialsRepository::new()),
    );
    let (_, api) = build_router(state);
    std::fs::write(out_path, serde_json::to_string_pretty(&api)?)?;
    info!(path = %out_path, "Exported OpenAPI 3.1 specification");
    Ok(())
}

async fn init_repositories() -> Result<RepoTriple, Box<dyn std::error::Error>> {
    if let Ok(database_url) = std::env::var("DATABASE_URL") {
        init_postgres_repos(&database_url).await
    } else {
        warn!("DATABASE_URL not set; running with in-memory repositories");
        Ok((
            Arc::new(InMemoryJobRepository::new()),
            Arc::new(InMemoryScrapeRunRepository::new()),
            Arc::new(InMemoryCredentialsRepository::new()),
        ))
    }
}

async fn init_postgres_repos(database_url: &str) -> Result<RepoTriple, Box<dyn std::error::Error>> {
    let pool = PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await?;
    let pg_jobs = PgJobRepository::new(pool.clone());
    pg_jobs.run_migrations().await?;
    info!("Connected to PostgreSQL and applied migrations");
    let vault = CredentialVault::from_env();
    Ok((
        Arc::new(pg_jobs),
        Arc::new(PgScrapeRunRepository::new(pool.clone())),
        Arc::new(PgCredentialsRepository::new(pool, vault)),
    ))
}

fn spawn_scheduled_scrape(state: &AppState) {
    let Ok(secs_str) = std::env::var("SCRAPE_INTERVAL_SECS") else {
        return;
    };
    let Ok(secs) = secs_str.parse::<u64>() else {
        return;
    };
    if secs == 0 {
        return;
    }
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

fn build_app_state(
    job_repo: Arc<dyn JobRepository>,
    run_repo: Arc<dyn ScrapeRunRepository>,
    creds_repo: Arc<dyn CredentialsRepository>,
) -> AppState {
    let scrapers = default_scrapers_with_creds(Some(Arc::clone(&creds_repo)));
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
        creds_repo,
        http_client: HttpScraperClient::new(),
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received");
}
