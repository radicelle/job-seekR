use std::collections::HashMap;
use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::facets::JobSearchResponse;
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{
    DEFAULT_JOB_TTL_DAYS, IntegrationStatus, PlatformStatus, ProviderCredentials, ScrapeRun,
    ScrapeStatus, SearchCriterion, SearchSession,
};
use jobseekr_domain::ports::{CredentialsRepository, JobRepository, ScrapeRunRepository};
use crate::security::vault::{CredentialVault, default_integration_catalog, mask_client_id};
use jobseekr_domain::services::filtering::expand_location_terms;
use jobseekr_domain::services::facets::compute_facets;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use uuid::Uuid;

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
}

fn push_location_clauses(qb: &mut QueryBuilder<'_, Postgres>, loc: &str) {
    let criteria = expand_location_terms(loc);
    if criteria.terms.is_empty() && !criteria.include_remote {
        return;
    }
    qb.push(" AND (");
    let mut first = true;
    if criteria.include_remote {
        qb.push("remote_policy = 'full_remote'");
        first = false;
    }
    for term in criteria.terms {
        if !first {
            qb.push(" OR ");
        }
        first = false;
        let pattern = format!("%{term}%");
        qb.push("(city ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(department, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(region, '') ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }
    qb.push(")");
}

fn push_filter_clauses(qb: &mut QueryBuilder<'_, Postgres>, filter: &JobFilter) {
    qb.push(" AND expires_at >= NOW()");

    if let Some(sid) = filter.search_id {
        qb.push(" AND search_id = ");
        qb.push_bind(sid);
    }
    if !filter.platforms.is_empty() {
        let slugs: Vec<String> = filter
            .platforms
            .iter()
            .map(|p| p.slug().to_string())
            .collect();
        qb.push(" AND platform = ANY(");
        qb.push_bind(slugs);
        qb.push(")");
    }

    if !filter.contract_types.is_empty() {
        let slugs: Vec<String> = filter
            .contract_types
            .iter()
            .map(|c| c.slug().to_string())
            .collect();
        qb.push(" AND contract_type = ANY(");
        qb.push_bind(slugs);
        qb.push(")");
    }

    if !filter.remote_policies.is_empty() {
        let slugs: Vec<String> = filter
            .remote_policies
            .iter()
            .map(|r| r.slug().to_string())
            .collect();
        qb.push(" AND remote_policy = ANY(");
        qb.push_bind(slugs);
        qb.push(")");
    }

    if !filter.experience_levels.is_empty() {
        let slugs: Vec<String> = filter
            .experience_levels
            .iter()
            .map(|e| e.slug().to_string())
            .collect();
        qb.push(" AND experience_level = ANY(");
        qb.push_bind(slugs);
        qb.push(")");
    }

    if let Some(min_sal) = filter.min_salary_eur {
        qb.push(" AND COALESCE(salary_max_eur, salary_min_eur, 0) >= ");
        qb.push_bind(min_sal as i32);
    }

    if let Some(max_sal) = filter.max_salary_eur {
        qb.push(" AND (salary_min_eur IS NULL OR salary_min_eur <= ");
        qb.push_bind(max_sal as i32);
        qb.push(")");
    }

    if let Some(days) = filter.posted_within_days {
        let cutoff = Utc::now() - Duration::days(i64::from(days));
        qb.push(" AND published_at >= ");
        qb.push_bind(cutoff);
    }

    if let Some(loc) = filter.location.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        push_location_clauses(qb, loc);
    }

    for skill in &filter.skills {
        let trimmed = skill.trim();
        if !trimmed.is_empty() {
            qb.push(" AND EXISTS (SELECT 1 FROM unnest(skills) AS s WHERE s ILIKE ");
            qb.push_bind(format!("%{trimmed}%"));
            qb.push(")");
        }
    }

    if let Some(q) = filter.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for tok in q.split_whitespace() {
            let pattern = format!("%{tok}%");
            qb.push(" AND (title ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR company_name ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR description ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR EXISTS (SELECT 1 FROM unnest(skills) AS sk WHERE sk ILIKE ");
            qb.push_bind(pattern);
            qb.push("))");
        }
    }
}

fn row_to_offer(row: &sqlx::postgres::PgRow) -> Result<JobOffer, DomainError> {
    let platform_str: String = row.try_get("platform").map_err(repo_err)?;
    let contract_str: String = row.try_get("contract_type").map_err(repo_err)?;
    let remote_str: String = row.try_get("remote_policy").map_err(repo_err)?;
    let exp_str: String = row.try_get("experience_level").map_err(repo_err)?;

    let salary_min: Option<i32> = row.try_get("salary_min_eur").map_err(repo_err)?;
    let salary_max: Option<i32> = row.try_get("salary_max_eur").map_err(repo_err)?;
    let salary = match (salary_min, salary_max) {
        (None, None) => None,
        (min, max) => SalaryRange::new(min.map(|v| v.max(0) as u32), max.map(|v| v.max(0) as u32)).ok(),
    };

    let search_criteria: Option<SearchCriterion> = row
        .try_get::<Option<serde_json::Value>, _>("search_criteria")
        .map_err(repo_err)?
        .and_then(|v| serde_json::from_value(v).ok());

    Ok(JobOffer {
        id: JobId(row.try_get("id").map_err(repo_err)?),
        platform: Platform::from_str(&platform_str)?,
        external_id: row.try_get("external_id").map_err(repo_err)?,
        title: row.try_get("title").map_err(repo_err)?,
        company: Company {
            name: row.try_get("company_name").map_err(repo_err)?,
            logo_url: row.try_get("company_logo_url").map_err(repo_err)?,
            website: row.try_get("company_website").map_err(repo_err)?,
            industry: row.try_get("company_industry").map_err(repo_err)?,
        },
        description: row.try_get("description").map_err(repo_err)?,
        location: Location {
            city: row.try_get("city").map_err(repo_err)?,
            department: row.try_get("department").map_err(repo_err)?,
            region: row.try_get("region").map_err(repo_err)?,
            country: row.try_get("country").map_err(repo_err)?,
        },
        contract_type: ContractType::from_str(&contract_str)?,
        remote_policy: RemotePolicy::from_str(&remote_str)?,
        experience_level: ExperienceLevel::from_str(&exp_str)?,
        salary,
        skills: row.try_get("skills").map_err(repo_err)?,
        url: row.try_get("url").map_err(repo_err)?,
        published_at: row.try_get("published_at").map_err(repo_err)?,
        scraped_at: row.try_get("scraped_at").map_err(repo_err)?,
        search_id: row.try_get("search_id").map_err(repo_err)?,
        search_criteria,
        expires_at: row.try_get("expires_at").map_err(repo_err)?,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn repo_err(err: sqlx::Error) -> DomainError {
    DomainError::Repository {
        message: err.to_string(),
    }
}

#[async_trait]
impl JobRepository for PgJobRepository {
    async fn upsert_batch(&self, offers: &[JobOffer]) -> Result<u32, DomainError> {
        let mut upserted: u32 = 0;
        for offer in offers {
            let dedup_key = offer.dedup_key();
            let sal_min = offer.salary.and_then(|s| s.min_eur).map(|v| v as i32);
            let sal_max = offer.salary.and_then(|s| s.max_eur).map(|v| v as i32);

            let criteria_json: Option<serde_json::Value> = offer
                .search_criteria
                .as_ref()
                .and_then(|c| serde_json::to_value(c).ok());
            let expires_at = offer
                .expires_at
                .unwrap_or_else(|| offer.scraped_at + Duration::days(DEFAULT_JOB_TTL_DAYS));

            sqlx::query(
                r#"
                INSERT INTO job_offers (
                    id, dedup_key, platform, external_id, title,
                    company_name, company_logo_url, company_website, company_industry,
                    description, city, department, region, country,
                    contract_type, remote_policy, experience_level,
                    salary_min_eur, salary_max_eur, skills, url, published_at, scraped_at,
                    search_id, search_criteria, expires_at
                ) VALUES (
                    $1, $2, $3, $4, $5,
                    $6, $7, $8, $9,
                    $10, $11, $12, $13, $14,
                    $15, $16, $17,
                    $18, $19, $20, $21, $22, $23,
                    $24, $25, $26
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
                "#,
            )
            .bind(offer.id.0)
            .bind(dedup_key)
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
            .bind(sal_min)
            .bind(sal_max)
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

            upserted = upserted.saturating_add(1);
        }
        Ok(upserted)
    }

    async fn search(&self, filter: &JobFilter) -> Result<JobSearchResponse, DomainError> {
        let mut qb = QueryBuilder::<Postgres>::new("SELECT * FROM job_offers WHERE TRUE");
        push_filter_clauses(&mut qb, filter);

        match filter.sort_by {
            SortBy::Newest | SortBy::Relevance => {
                qb.push(" ORDER BY published_at DESC");
            }
            SortBy::SalaryDesc => {
                qb.push(" ORDER BY COALESCE(salary_max_eur, salary_min_eur, 0) DESC, published_at DESC");
            }
        }

        let rows = qb.build().fetch_all(&self.pool).await.map_err(repo_err)?;
        let all_matched: Vec<JobOffer> = rows
            .iter()
            .map(row_to_offer)
            .collect::<Result<Vec<_>, _>>()?;

        let total = all_matched.len() as u64;
        let facets = compute_facets(all_matched.iter());

        let offset = (filter.page.saturating_sub(1) as usize).saturating_mul(filter.page_size as usize);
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
        let rows = sqlx::query("SELECT platform, COUNT(*)::BIGINT AS cnt FROM job_offers GROUP BY platform")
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
            r#"
            INSERT INTO search_sessions (id, criteria, created_at, expires_at)
            VALUES ($1, $2, $3, $4)
            "#,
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

        let mut runs = Vec::with_capacity(rows.len());
        for row in rows {
            let platform_str: String = row.try_get("platform").map_err(repo_err)?;
            let status_str: String = row.try_get("status").map_err(repo_err)?;
            let id: Uuid = row.try_get("id").map_err(repo_err)?;
            let jobs_found: i32 = row.try_get("jobs_found").map_err(repo_err)?;
            let jobs_upserted: i32 = row.try_get("jobs_upserted").map_err(repo_err)?;
            let duration_ms: i64 = row.try_get("duration_ms").map_err(repo_err)?;
            let error_message: Option<String> = row.try_get("error_message").map_err(repo_err)?;
            let started_at: DateTime<Utc> = row.try_get("started_at").map_err(repo_err)?;
            let finished_at: DateTime<Utc> = row.try_get("finished_at").map_err(repo_err)?;

            runs.push(ScrapeRun {
                id,
                search_id: row.try_get("search_id").map_err(repo_err)?,
                platform: Platform::from_str(&platform_str)?,
                status: parse_status(&status_str),
                jobs_found: jobs_found.max(0) as u32,
                jobs_upserted: jobs_upserted.max(0) as u32,
                duration_ms: duration_ms.max(0) as u64,
                error_message,
                started_at,
                finished_at,
            });
        }
        Ok(runs)
    }

    async fn latest_per_platform(&self) -> Result<Vec<PlatformStatus>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT DISTINCT ON (platform) platform, status, finished_at
            FROM scrape_runs
            ORDER BY platform, started_at DESC
            "#,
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

/// Postgres-backed encrypted `CredentialsRepository` using AES-256-GCM.
#[derive(Clone)]
pub struct PgCredentialsRepository {
    pool: PgPool,
    vault: CredentialVault,
}

impl PgCredentialsRepository {
    pub fn new(pool: PgPool, vault: CredentialVault) -> Self {
        Self { pool, vault }
    }
}

#[async_trait]
impl CredentialsRepository for PgCredentialsRepository {
    async fn upsert(
        &self,
        provider: &str,
        creds: &ProviderCredentials,
    ) -> Result<IntegrationStatus, DomainError> {
        let masked = mask_client_id(&creds.client_id);
        let encrypted = self.vault.encrypt_json(creds)?;
        sqlx::query(
            r#"
            INSERT INTO provider_credentials (provider, client_id_masked, encrypted_payload, updated_at)
            VALUES ($1, $2, $3, NOW())
            ON CONFLICT (provider) DO UPDATE SET
                client_id_masked = EXCLUDED.client_id_masked,
                encrypted_payload = EXCLUDED.encrypted_payload,
                updated_at = NOW()
            "#,
        )
        .bind(provider)
        .bind(&masked)
        .bind(&encrypted)
        .execute(&self.pool)
        .await
        .map_err(repo_err)?;

        let mut catalog = default_integration_catalog();
        if let Some(entry) = catalog.iter_mut().find(|i| i.provider == provider) {
            entry.connected = true;
            entry.client_id_masked = Some(masked);
            return Ok(entry.clone());
        }
        Err(DomainError::UnknownPlatform {
            slug: provider.to_string(),
        })
    }

    async fn get_decrypted(
        &self,
        provider: &str,
    ) -> Result<Option<ProviderCredentials>, DomainError> {
        let row = sqlx::query(
            "SELECT encrypted_payload FROM provider_credentials WHERE provider = $1",
        )
        .bind(provider)
        .fetch_optional(&self.pool)
        .await
        .map_err(repo_err)?;

        match row {
            Some(r) => {
                let payload: String = r.try_get("encrypted_payload").map_err(repo_err)?;
                let creds = self.vault.decrypt_json::<ProviderCredentials>(&payload)?;
                Ok(Some(creds))
            }
            None => Ok(None),
        }
    }

    async fn list_statuses(&self) -> Result<Vec<IntegrationStatus>, DomainError> {
        let rows = sqlx::query("SELECT provider, client_id_masked FROM provider_credentials")
            .fetch_all(&self.pool)
            .await
            .map_err(repo_err)?;

        let mut map: HashMap<String, String> = HashMap::new();
        for row in rows {
            let provider: String = row.try_get("provider").map_err(repo_err)?;
            let masked: String = row.try_get("client_id_masked").map_err(repo_err)?;
            map.insert(provider, masked);
        }

        let mut catalog = default_integration_catalog();
        for item in &mut catalog {
            if let Some(masked) = map.get(&item.provider) {
                item.connected = true;
                item.client_id_masked = Some(masked.clone());
            }
        }
        Ok(catalog)
    }

    async fn delete(&self, provider: &str) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM provider_credentials WHERE provider = $1")
            .bind(provider)
            .execute(&self.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }
}
