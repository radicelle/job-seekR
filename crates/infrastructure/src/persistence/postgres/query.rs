use std::str::FromStr;

use chrono::{Duration, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::filter::JobFilter;
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::services::filtering::expand_location_terms;
use sqlx::{Postgres, QueryBuilder, Row};

#[allow(clippy::needless_pass_by_value)]
pub(super) fn repo_err(err: sqlx::Error) -> DomainError {
    DomainError::Repository {
        message: err.to_string(),
    }
}

fn push_slug_any(qb: &mut QueryBuilder<'_, Postgres>, col: &str, slugs: Vec<String>) {
    if slugs.is_empty() {
        return;
    }
    qb.push(" AND ");
    qb.push(col);
    qb.push(" = ANY(");
    qb.push_bind(slugs);
    qb.push(")");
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

fn push_text_and_skill_clauses(qb: &mut QueryBuilder<'_, Postgres>, filter: &JobFilter) {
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

pub(super) fn push_filter_clauses(qb: &mut QueryBuilder<'_, Postgres>, filter: &JobFilter) {
    qb.push(" AND expires_at >= NOW()");
    if let Some(sid) = filter.search_id {
        qb.push(" AND search_id = ");
        qb.push_bind(sid);
    }
    push_slug_any(qb, "platform", filter.platforms.iter().map(|p| p.slug().to_string()).collect());
    push_slug_any(qb, "contract_type", filter.contract_types.iter().map(|c| c.slug().to_string()).collect());
    push_slug_any(qb, "remote_policy", filter.remote_policies.iter().map(|r| r.slug().to_string()).collect());
    push_slug_any(qb, "experience_level", filter.experience_levels.iter().map(|e| e.slug().to_string()).collect());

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
        qb.push(" AND published_at >= ");
        qb.push_bind(Utc::now() - Duration::days(i64::from(days)));
    }
    if let Some(loc) = filter.location.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        push_location_clauses(qb, loc);
    }
    push_text_and_skill_clauses(qb, filter);
}

pub(super) fn row_to_offer(row: &sqlx::postgres::PgRow) -> Result<JobOffer, DomainError> {
    let platform_str: String = row.try_get("platform").map_err(repo_err)?;
    let contract_str: String = row.try_get("contract_type").map_err(repo_err)?;
    let remote_str: String = row.try_get("remote_policy").map_err(repo_err)?;
    let exp_str: String = row.try_get("experience_level").map_err(repo_err)?;

    let salary_min: Option<i32> = row.try_get("salary_min_eur").map_err(repo_err)?;
    let salary_max: Option<i32> = row.try_get("salary_max_eur").map_err(repo_err)?;
    let salary = match (salary_min, salary_max) {
        (None, None) => None,
        (min, max) => {
            SalaryRange::new(min.map(|v| v.max(0) as u32), max.map(|v| v.max(0) as u32)).ok()
        }
    };
    let search_criteria = row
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
