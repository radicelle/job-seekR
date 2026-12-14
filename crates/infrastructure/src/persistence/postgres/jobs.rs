use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::facets::JobSearchResponse;
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{JobId, JobOffer};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{DEFAULT_JOB_TTL_DAYS, SearchSession};
use jobseekr_domain::ports::JobRepository;
use jobseekr_domain::services::facets::compute_facets;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use super::query::{push_filter_clauses, repo_err, row_to_offer};

const UPSERT_JOB_SQL: &str = r#"
INSERT INTO job_offers (
    id, dedup_key, platform, external_id, title,
    company_name, company_logo_url, company_website, company_industry,
    description, city, department, region, country,
    contract_type, remote_policy, experience_level,
    salary_min_eur, salary_max_eur, skills, url, published_at, scraped_at,
    search_id, search_criteria, expires_at
) VALUES (
    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
    $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26
)
ON CONFLICT (dedup_key) DO UPDATE SET
    description = CASE WHEN length(EXCLUDED.description) > length(job_offers.description)
                       THEN EXCLUDED.description ELSE job_offers.description END,
    salary_min_eur = COALESCE(job_offers.salary_min_eur, EXCLUDED.salary_min_eur),
    salary_max_eur = COALESCE(job_offers.salary_max_eur, EXCLUDED.salary_max_eur),
    skills = (SELECT ARRAY(SELECT DISTINCT unnest(job_offers.skills || EXCLUDED.skills))),
    scraped_at = GREATEST(job_offers.scraped_at, EXCLUDED.scraped_at),
    search_id = COALESCE(EXCLUDED.search_id, job_offers.search_id),
    search_criteria = COALESCE(EXCLUDED.search_criteria, job_offers.search_criteria),
    expires_at = GREATEST(job_offers.expires_at, EXCLUDED.expires_at)
"#;

/// Postgres-backed `JobRepository` using parameterized `sqlx::QueryBuilder`
/// and French full-text + GIN array indexes.
#[derive(Clone)]
pub struct PgJobRepository {
    pool: PgPool,
}

impl PgJobRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn run_migrations(&self) -> Result<(), DomainError> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|e| DomainError::Repository {
                message: format!("migration failed: {e}"),
            })
    }

    async fn upsert_one(&self, offer: &JobOffer) -> Result<(), DomainError> {
        let criteria_json = offer
            .search_criteria
            .as_ref()
            .and_then(|c| serde_json::to_value(c).ok());
        let expires_at = offer
            .expires_at
            .unwrap_or_else(|| offer.scraped_at + Duration::days(DEFAULT_JOB_TTL_DAYS));

        sqlx::query(UPSERT_JOB_SQL)
            .bind(offer.id.0)
            .bind(offer.dedup_key())
            .bind(offer.platform.slug())
            .bind(&offer.external_id)
            .bind(&offer.title)
            .bind(&offer.company.name)
            .bind(&offer.company.logo_url)
            .bind(&offer.company.website)
            .bind(&offer.company.industry)
            .bind(&offer.description)
            .bind(&offer.location.city)
            .bind(&offer.location.department)
            .bind(&offer.location.region)
            .bind(&offer.location.country)
            .bind(offer.contract_type.slug())
            .bind(offer.remote_policy.slug())
            .bind(offer.experience_level.slug())
            .bind(offer.salary.and_then(|s| s.min_eur).map(|v| v as i32))
            .bind(offer.salary.and_then(|s| s.max_eur).map(|v| v as i32))
            .bind(&offer.skills)
            .bind(&offer.url)
            .bind(offer.published_at)
            .bind(offer.scraped_at)
            .bind(offer.search_id)
            .bind(criteria_json)
            .bind(expires_at)
            .execute(&self.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }
}

#[async_trait]
impl JobRepository for PgJobRepository {
    async fn upsert_batch(&self, offers: &[JobOffer]) -> Result<u32, DomainError> {
        let mut upserted: u32 = 0;
        for offer in offers {
            self.upsert_one(offer).await?;
            upserted = upserted.saturating_add(1);
        }
        Ok(upserted)
    }

    async fn search(&self, filter: &JobFilter) -> Result<JobSearchResponse, DomainError> {
        let mut qb = QueryBuilder::<Postgres>::new("SELECT * FROM job_offers WHERE TRUE");
        push_filter_clauses(&mut qb, filter);
        match filter.sort_by {
            SortBy::Newest | SortBy::Relevance => qb.push(" ORDER BY published_at DESC"),
            SortBy::SalaryDesc => {
                qb.push(" ORDER BY COALESCE(salary_max_eur, salary_min_eur, 0) DESC, published_at DESC")
            }
        };

        let rows = qb.build().fetch_all(&self.pool).await.map_err(repo_err)?;
        let all_matched: Vec<JobOffer> = rows.iter().map(row_to_offer).collect::<Result<_, _>>()?;
        let total = all_matched.len() as u64;
        let facets = compute_facets(all_matched.iter());
        let offset =
            (filter.page.saturating_sub(1) as usize).saturating_mul(filter.page_size as usize);
        let items = all_matched
            .into_iter()
            .skip(offset)
            .take(filter.page_size as usize)
            .collect();

        Ok(JobSearchResponse {
            items,
            total,
            page: filter.page,
            page_size: filter.page_size,
            facets,
            elapsed_ms: 0,
        })
    }

    async fn get_by_id(&self, id: JobId) -> Result<Option<JobOffer>, DomainError> {
        let row = sqlx::query("SELECT * FROM job_offers WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(repo_err)?;
        row.as_ref().map(row_to_offer).transpose()
    }

    async fn count_by_platform(&self) -> Result<Vec<(Platform, u64)>, DomainError> {
        let rows =
            sqlx::query("SELECT platform, COUNT(*)::BIGINT AS cnt FROM job_offers GROUP BY platform")
                .fetch_all(&self.pool)
                .await
                .map_err(repo_err)?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let slug: String = row.try_get("platform").map_err(repo_err)?;
            let cnt: i64 = row.try_get("cnt").map_err(repo_err)?;
            if let Ok(platform) = Platform::from_str(&slug) {
                out.push((platform, cnt.max(0) as u64));
            }
        }
        Ok(out)
    }

    async fn record_search_session(&self, session: &SearchSession) -> Result<(), DomainError> {
        let criteria_json = serde_json::to_value(&session.criteria).map_err(|e| {
            DomainError::Repository {
                message: format!("serialize criteria failed: {e}"),
            }
        })?;
        sqlx::query(
            "INSERT INTO search_sessions (id, criteria, created_at, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(session.id)
        .bind(criteria_json)
        .bind(session.created_at)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await
        .map_err(repo_err)?;
        Ok(())
    }

    async fn purge_expired(&self, now: DateTime<Utc>) -> Result<u32, DomainError> {
        let deleted_jobs = sqlx::query("DELETE FROM job_offers WHERE expires_at < $1")
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(repo_err)?
            .rows_affected();
        sqlx::query("DELETE FROM search_sessions WHERE expires_at < $1")
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(repo_err)?;
        Ok(u32::try_from(deleted_jobs).unwrap_or(u32::MAX))
    }
}
