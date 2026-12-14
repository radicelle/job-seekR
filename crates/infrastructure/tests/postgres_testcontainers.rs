use chrono::Utc;
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{ScrapeRun, ScrapeStatus};
use jobseekr_domain::ports::{JobRepository, ScrapeRunRepository};
use jobseekr_infrastructure::persistence::postgres::{PgJobRepository, PgScrapeRunRepository};
use sqlx::postgres::PgPoolOptions;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use uuid::Uuid;

#[tokio::test]
async fn postgres_testcontainer_persists_filters_and_deduplicates() {
    let container = Postgres::default()
        .start()
        .await
        .expect("start postgres testcontainer");
    let host_port = container.get_host_port_ipv4(5432).await.expect("port");
    let database_url = format!("postgres://postgres:postgres@127.0.0.1:{host_port}/postgres");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("connect to postgres testcontainer");

    let job_repo = PgJobRepository::new(pool.clone());
    job_repo.run_migrations().await.expect("run migrations");

    let now = Utc::now();
    let mut offer1 = JobOffer {
        id: JobId::new_random(),
        platform: Platform::WelcomeToTheJungle,
        external_id: "wttj-1".to_string(),
        title: "Staff Rust Engineer".to_string(),
        company: Company {
            name: "Qonto".to_string(),
            logo_url: None,
            website: None,
            industry: Some("FinTech".to_string()),
        },
        description: "Architecture DDD en Rust et PostgreSQL.".to_string(),
        location: Location::france("Paris"),
        contract_type: ContractType::Cdi,
        remote_policy: RemotePolicy::Hybrid,
        experience_level: ExperienceLevel::Lead,
        salary: SalaryRange::new(Some(80_000), Some(100_000)).ok(),
        skills: vec!["Rust".to_string(), "PostgreSQL".to_string()],
        url: "https://www.welcometothejungle.com/fr/jobs/qonto-rust".to_string(),
        published_at: now,
        scraped_at: now,
        search_id: None,
        search_criteria: None,
        expires_at: None,
    };
    offer1.id = JobId::from_dedup_key(&offer1.dedup_key());

    let upserted = job_repo.upsert_batch(&[offer1.clone()]).await.expect("upsert");
    assert_eq!(upserted, 1);

    let filter = JobFilter {
        query: Some("Rust".to_string()),
        platforms: vec![Platform::WelcomeToTheJungle],
        min_salary_eur: Some(75_000),
        sort_by: SortBy::SalaryDesc,
        ..Default::default()
    };
    let search_res = job_repo.search(&filter).await.expect("search");
    assert_eq!(search_res.total, 1);
    assert_eq!(search_res.items[0].id, offer1.id);

    let run_repo = PgScrapeRunRepository::new(pool);
    let run = ScrapeRun {
        id: Uuid::new_v4(),
        search_id: None,
        platform: Platform::WelcomeToTheJungle,
        status: ScrapeStatus::Success,
        jobs_found: 1,
        jobs_upserted: 1,
        duration_ms: 120,
        error_message: None,
        started_at: now,
        finished_at: now,
    };
    run_repo.record_run(&run).await.expect("record run");
    let recent = run_repo.list_recent(5).await.expect("list recent");
    assert_eq!(recent.len(), 1);
}
