use chrono::{DateTime, Duration, Utc};

use crate::model::facets::JobSearchResponse;
use crate::model::filter::{JobFilter, SortBy, validate_filter};
use crate::model::job::JobOffer;
use crate::services::facets::compute_facets;
use crate::errors::DomainError;

/// Case-insensitive substring check without allocating a new lowercase `String`
/// when both haystack and needle are ASCII, falling back cleanly for Unicode.
#[inline]
pub fn contains_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        return haystack
            .as_bytes()
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Evaluates whether `job` satisfies all criteria in `filter`.
pub fn matches_filter(job: &JobOffer, filter: &JobFilter, now: DateTime<Utc>) -> bool {
    if !filter.platforms.is_empty() && !filter.platforms.contains(&job.platform) {
        return false;
    }
    if !filter.contract_types.is_empty() && !filter.contract_types.contains(&job.contract_type) {
        return false;
    }
    if !filter.remote_policies.is_empty() && !filter.remote_policies.contains(&job.remote_policy) {
        return false;
    }
    if !filter.experience_levels.is_empty()
        && !filter.experience_levels.contains(&job.experience_level)
    {
        return false;
    }

    if let Some(min_req) = filter.min_salary_eur {
        let Some(sal) = job.salary else {
            return false;
        };
        let offer_max_or_min = sal.max_eur.or(sal.min_eur).unwrap_or(0);
        if offer_max_or_min < min_req {
            return false;
        }
    }

    if let Some(max_req) = filter.max_salary_eur
        && let Some(sal) = job.salary
        && let Some(offer_min) = sal.min_eur
        && offer_min > max_req
    {
        return false;
    }

    if let Some(days) = filter.posted_within_days {
        let cutoff = now - Duration::days(i64::from(days));
        if job.published_at < cutoff {
            return false;
        }
    }

    if let Some(loc_q) = filter.location.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let city_match = contains_case_insensitive(&job.location.city, loc_q);
        let dept_match = job
            .location
            .department
            .as_deref()
            .is_some_and(|d| contains_case_insensitive(d, loc_q));
        let region_match = job
            .location
            .region
            .as_deref()
            .is_some_and(|r| contains_case_insensitive(r, loc_q));
        if !city_match && !dept_match && !region_match {
            return false;
        }
    }

    if !filter.skills.is_empty() {
        let has_all_skills = filter.skills.iter().all(|req_skill| {
            let trimmed = req_skill.trim();
            trimmed.is_empty()
                || job
                    .skills
                    .iter()
                    .any(|s| contains_case_insensitive(s, trimmed))
        });
        if !has_all_skills {
            return false;
        }
    }

    if let Some(q) = filter.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let tokens: Vec<&str> = q.split_whitespace().collect();
        let all_tokens_match = tokens.iter().all(|tok| {
            contains_case_insensitive(&job.title, tok)
                || contains_case_insensitive(&job.company.name, tok)
                || contains_case_insensitive(&job.description, tok)
                || job
                    .skills
                    .iter()
                    .any(|s| contains_case_insensitive(s, tok))
        });
        if !all_tokens_match {
            return false;
        }
    }

    true
}

/// Computes a deterministic relevance score for sorting when `SortBy::Relevance` is active.
pub fn score_relevance(job: &JobOffer, filter: &JobFilter, now: DateTime<Utc>) -> u32 {
    let mut score: u32 = 0;

    if let Some(q) = filter.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for tok in q.split_whitespace() {
            if contains_case_insensitive(&job.title, tok) {
                score = score.saturating_add(40);
            }
            if job.skills.iter().any(|s| contains_case_insensitive(s, tok)) {
                score = score.saturating_add(25);
            }
            if contains_case_insensitive(&job.company.name, tok) {
                score = score.saturating_add(15);
            }
            if contains_case_insensitive(&job.description, tok) {
                score = score.saturating_add(5);
            }
        }
    }

    if job.salary.as_ref().is_some_and(|s| !s.is_empty()) {
        score = score.saturating_add(10);
    }

    let age_days = u32::try_from((now - job.published_at).num_days().max(0)).unwrap_or(u32::MAX);
    let recency_bonus = 30u32.saturating_sub(age_days.min(30));
    score.saturating_add(recency_bonus)
}

/// Filters, scores, ranks, computes facets, and paginates `jobs` in-memory.
/// Shared by the Rust backend (in-memory/fallback) and the WebAssembly frontend engine.
pub fn filter_and_rank_jobs(
    jobs: &[JobOffer],
    filter: &JobFilter,
    now: DateTime<Utc>,
) -> Result<JobSearchResponse, DomainError> {
    validate_filter(filter)?;

    let mut matched: Vec<(&JobOffer, u32)> = jobs
        .iter()
        .filter(|job| matches_filter(job, filter, now))
        .map(|job| (job, score_relevance(job, filter, now)))
        .collect();

    match filter.sort_by {
        SortBy::Relevance => {
            matched.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| b.0.published_at.cmp(&a.0.published_at))
            });
        }
        SortBy::Newest => {
            matched.sort_by_key(|a| std::cmp::Reverse(a.0.published_at));
        }
        SortBy::SalaryDesc => {
            matched.sort_by(|a, b| {
                let sa = a.0.salary.and_then(|s| s.midpoint_eur()).unwrap_or(0);
                let sb = b.0.salary.and_then(|s| s.midpoint_eur()).unwrap_or(0);
                sb.cmp(&sa)
                    .then_with(|| b.0.published_at.cmp(&a.0.published_at))
            });
        }
    }

    let total = matched.len() as u64;
    let facets = compute_facets(matched.iter().map(|(job, _)| *job));

    let offset = (filter.page.saturating_sub(1) as usize).saturating_mul(filter.page_size as usize);
    let items: Vec<JobOffer> = matched
        .into_iter()
        .skip(offset)
        .take(filter.page_size as usize)
        .map(|(job, _)| job.clone())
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
