use chrono::{DateTime, Duration, Utc};

use crate::model::facets::JobSearchResponse;
use crate::model::filter::{JobFilter, SortBy, validate_filter};
use crate::model::job::{JobOffer, RemotePolicy};
use crate::services::facets::compute_facets;
use crate::errors::DomainError;

/// Parsed multi-city / French region location filter criteria (`OR` semantics).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocationCriteria {
    pub terms: Vec<String>,
    pub include_remote: bool,
}

/// Lowercases `input` and folds common French diacritics for accent-tolerant matching.
pub fn fold_accents_lower(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Splits a location query on `,`, `;`, or `|` and expands known French regions/zones
/// (e.g. `IDF`, `Bretagne`, `PACA`, `Remote`) into matching cities and department codes.
pub fn expand_location_terms(raw_location: &str) -> LocationCriteria {
    let mut criteria = LocationCriteria::default();
    for part in raw_location.split([',', ';', '|']) {
        let folded = fold_accents_lower(part.trim());
        if folded.is_empty() {
            continue;
        }
        match folded.as_str() {
            "idf" | "ile-de-france" | "ile de france" | "region parisienne" => {
                criteria.terms.extend(
                    ["ile-de-france", "paris", "75", "77", "78", "91", "92", "93", "94", "95"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "auvergne-rhone-alpes" | "rhone-alpes" | "ara" => {
                criteria.terms.extend(
                    ["auvergne-rhone-alpes", "rhone-alpes", "lyon", "grenoble", "annecy", "69", "38", "01", "42", "73", "74", "63"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "paca" | "provence" | "cote d'azur" => {
                criteria.terms.extend(
                    ["provence", "paca", "marseille", "nice", "toulon", "aix", "13", "06", "83", "84"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "occitanie" => {
                criteria.terms.extend(
                    ["occitanie", "toulouse", "montpellier", "31", "34", "30"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "nouvelle-aquitaine" | "aquitaine" => {
                criteria.terms.extend(
                    ["nouvelle-aquitaine", "aquitaine", "bordeaux", "33", "64", "86"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "bretagne" => {
                criteria.terms.extend(
                    ["bretagne", "rennes", "brest", "35", "29", "22", "56"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "pays de la loire" => {
                criteria.terms.extend(
                    ["pays de la loire", "nantes", "angers", "44", "49", "72", "85"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "hauts-de-france" | "nord" => {
                criteria.terms.extend(
                    ["hauts-de-france", "lille", "59", "62", "80"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "grand est" | "alsace" | "lorraine" => {
                criteria.terms.extend(
                    ["grand est", "strasbourg", "nancy", "metz", "reims", "67", "68", "54", "57", "51"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "normandie" => {
                criteria.terms.extend(
                    ["normandie", "caen", "rouen", "le havre", "14", "76", "50", "27", "61"]
                        .into_iter()
                        .map(str::to_string),
                );
            }
            "remote" | "teletravail" | "full remote" => {
                criteria.include_remote = true;
                criteria.terms.push("remote".to_string());
            }
            _ => criteria.terms.push(folded),
        }
    }
    criteria
}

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
    if job.expires_at.is_some_and(|exp| exp < now) {
        return false;
    }
    if let Some(sid) = filter.search_id
        && job.search_id != Some(sid)
    {
        return false;
    }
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
        let criteria = expand_location_terms(loc_q);
        if !criteria.terms.is_empty() || criteria.include_remote {
            let city_folded = fold_accents_lower(&job.location.city);
            let dept_folded = job.location.department.as_deref().map(fold_accents_lower);
            let region_folded = job.location.region.as_deref().map(fold_accents_lower);

            let remote_match =
                criteria.include_remote && job.remote_policy == RemotePolicy::FullRemote;
            let term_match = criteria.terms.iter().any(|term| {
                let stem = if term.len() >= 5 && term.ends_with('s') {
                    term.trim_end_matches('s')
                } else {
                    term.as_str()
                };
                city_folded.contains(term)
                    || (stem != term.as_str() && city_folded.contains(stem))
                    || dept_folded.as_deref().is_some_and(|d| d.contains(term))
                    || region_folded.as_deref().is_some_and(|r| r.contains(term))
            });
            if !remote_match && !term_match {
                return false;
            }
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
