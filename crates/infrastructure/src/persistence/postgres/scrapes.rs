use std::collections::HashMap;
use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{PlatformStatus, ScrapeRun, ScrapeStatus};
use jobseekr_domain::ports::ScrapeRunRepository;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::query::repo_err;

/// Postgres-backed `ScrapeRunRepository`.
#[derive(Clone)]
pub struct PgScrapeRunRepository {
    pool: PgPool,
}

impl PgScrapeRunRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn parse_status(raw: &str) -> ScrapeStatus {
    match raw {
        "success" => ScrapeStatus::Success,
        "partial" => ScrapeStatus::Partial,
        "blocked" => ScrapeStatus::Blocked,
        "rate_limited" => ScrapeStatus::RateLimited,
        _ => ScrapeStatus::Failed,
    }
}

fn status_slug(status: ScrapeStatus) -> &'static str {
    match status {
        ScrapeStatus::Success => "success",
        ScrapeStatus::Partial => "partial",
        ScrapeStatus::Blocked => "blocked",
        ScrapeStatus::RateLimited => "rate_limited",
        ScrapeStatus::Failed => "failed",
    }
}

fn row_to_run(row: &sqlx::postgres::PgRow) -> Result<ScrapeRun, DomainError> {
    let platform_str: String = row.try_get("platform").map_err(repo_err)?;
    let status_str: String = row.try_get("status").map_err(repo_err)?;
    let jobs_found: i32 = row.try_get("jobs_found").map_err(repo_err)?;
    let jobs_upserted: i32 = row.try_get("jobs_upserted").map_err(repo_err)?;
    let duration_ms: i64 = row.try_get("duration_ms").map_err(repo_err)?;

    Ok(ScrapeRun {
        id: row.try_get::<Uuid, _>("id").map_err(repo_err)?,
        search_id: row.try_get("search_id").map_err(repo_err)?,
        platform: Platform::from_str(&platform_str)?,
        status: parse_status(&status_str),
        jobs_found: jobs_found.max(0) as u32,
        jobs_upserted: jobs_upserted.max(0) as u32,
        duration_ms: duration_ms.max(0) as u64,
        error_message: row.try_get("error_message").map_err(repo_err)?,
        started_at: row.try_get("started_at").map_err(repo_err)?,
        finished_at: row.try_get("finished_at").map_err(repo_err)?,
    })
}

#[async_trait]
impl ScrapeRunRepository for PgScrapeRunRepository {
    async fn record_run(&self, run: &ScrapeRun) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO scrape_runs (
                id, search_id, platform, status, jobs_found, jobs_upserted,
                duration_ms, error_message, started_at, finished_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(run.id)
        .bind(run.search_id)
        .bind(run.platform.slug())
        .bind(status_slug(run.status))
        .bind(run.jobs_found as i32)
        .bind(run.jobs_upserted as i32)
        .bind(run.duration_ms as i64)
        .bind(&run.error_message)
        .bind(run.started_at)
        .bind(run.finished_at)
        .execute(&self.pool)
        .await
        .map_err(repo_err)?;
        Ok(())
    }

    async fn list_recent(&self, limit: u32) -> Result<Vec<ScrapeRun>, DomainError> {
        let rows = sqlx::query("SELECT * FROM scrape_runs ORDER BY started_at DESC LIMIT $1")
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(repo_err)?;
        rows.iter().map(row_to_run).collect()
    }

    async fn latest_per_platform(&self) -> Result<Vec<PlatformStatus>, DomainError> {
        let rows = sqlx::query(
            "SELECT DISTINCT ON (platform) platform, status, finished_at FROM scrape_runs ORDER BY platform, started_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(repo_err)?;

        let mut map: HashMap<Platform, (ScrapeStatus, DateTime<Utc>)> = HashMap::new();
        for row in rows {
            let platform_str: String = row.try_get("platform").map_err(repo_err)?;
            let status_str: String = row.try_get("status").map_err(repo_err)?;
            let finished_at: DateTime<Utc> = row.try_get("finished_at").map_err(repo_err)?;
            if let Ok(platform) = Platform::from_str(&platform_str) {
                map.insert(platform, (parse_status(&status_str), finished_at));
            }
        }

        Ok(map
            .into_iter()
            .map(|(platform, (status, finished_at))| {
                let info = platform.info();
                PlatformStatus {
                    platform,
                    display_name: info.display_name,
                    base_url: info.base_url,
                    focus_area: info.focus_area,
                    job_count: 0,
                    last_status: Some(status),
                    last_scraped_at: Some(finished_at),
                }
            })
            .collect())
    }
}
