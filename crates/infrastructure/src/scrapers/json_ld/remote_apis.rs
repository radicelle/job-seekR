use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{
    ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use serde_json::Value;

use super::common::{
    OfferDraft, build_offer, extract_skills, extract_string_tags, merge_json_skills,
    normalize_ws, parse_date_loose, resolve_url, strip_html_tags, value_id_str,
};

/// Extracts `JobOffer`s from Remotive's public API (`/api/remote-jobs`).
pub fn extract_remotive_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_remotive_item(item, base_url, idx, now))
        .collect()
}

fn parse_remotive_item(
    item: &Value,
    base_url: &str,
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())?;
    let company_name = non_empty_str(item, "company_name", "Entreprise");
    let description = non_empty_html(item, "description", &title);
    let city = non_empty_str(item, "candidate_required_location", "Remote");
    let job_type = item.get("job_type").and_then(Value::as_str).unwrap_or_default();
    let tags = extract_string_tags(item, "tags");
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
    let published_at = item
        .get("publication_date")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::Remotive,
        external_id: value_id_str(item.get("id"), format!("remotive-{idx}")),
        contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
        remote_policy: RemotePolicy::FullRemote,
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: merge_json_skills(tags, &format!("{title} {description}")),
        title,
        company_name,
        company_logo: item.get("company_logo").and_then(Value::as_str).map(str::to_string),
        description,
        location: Location::france(city),
        salary: None,
        url,
        published_at,
        scraped_at: now,
    }))
}

/// Extracts `JobOffer`s from Arbeitnow's public API (`/api/job-board-api`), filtering by `query` tokens.
pub fn extract_arbeitnow_json_offers(
    json_body: &str,
    base_url: &str,
    query: Option<&str>,
) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let tokens = tokenize_query(query, 1);
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_arbeitnow_item(item, base_url, &tokens, idx, now))
        .take(30)
        .collect()
}

fn parse_arbeitnow_item(
    item: &Value,
    base_url: &str,
    tokens: &[String],
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())?;
    let description = non_empty_html(item, "description", &title);
    let tags = extract_string_tags(item, "tags");
    if !tokens.is_empty() {
        let haystack = format!("{title} {description} {}", tags.join(" ")).to_ascii_lowercase();
        if !tokens.iter().any(|tok| haystack.contains(tok)) {
            return None;
        }
    }
    let is_remote = item.get("remote").and_then(Value::as_bool).unwrap_or(false);
    let job_type = item
        .get("job_types")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .unwrap_or_default();
    let published_at = item
        .get("created_at")
        .and_then(Value::as_i64)
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
        .unwrap_or(now);
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));

    Some(build_offer(OfferDraft {
        platform: Platform::Arbeitnow,
        external_id: value_id_str(item.get("slug"), format!("arbeitnow-{idx}")),
        contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
        remote_policy: if is_remote {
            RemotePolicy::FullRemote
        } else {
            RemotePolicy::OnSite
        },
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: merge_json_skills(tags, &format!("{title} {description}")),
        title,
        company_name: non_empty_str(item, "company_name", "Entreprise"),
        company_logo: None,
        description,
        location: Location::france(non_empty_str(item, "location", "Remote")),
        salary: None,
        url,
        published_at,
        scraped_at: now,
    }))
}

/// Extracts `JobOffer`s from Jobicy's public API (`/api/v2/remote-jobs`).
pub fn extract_jobicy_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_jobicy_item(item, base_url, idx, now))
        .collect()
}

fn parse_jobicy_item(
    item: &Value,
    base_url: &str,
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = item
        .get("jobTitle")
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())?;
    let description = non_empty_html(item, "jobExcerpt", &title);
    let job_type = item
        .get("jobType")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .unwrap_or_default();
    let job_level = item.get("jobLevel").and_then(Value::as_str).unwrap_or_default();
    let sal_min = item
        .get("annualSalaryMin")
        .and_then(Value::as_f64)
        .map(|v| v.round().max(0.0) as u32);
    let sal_max = item
        .get("annualSalaryMax")
        .and_then(Value::as_f64)
        .map(|v| v.round().max(0.0) as u32);
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
    let published_at = item
        .get("pubDate")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::Jobicy,
        external_id: value_id_str(item.get("id"), format!("jobicy-{idx}")),
        contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
        remote_policy: RemotePolicy::FullRemote,
        experience_level: ExperienceLevel::parse_loose(&format!("{job_level} {title}")),
        skills: extract_skills(&format!("{title} {description}")),
        title,
        company_name: non_empty_str(item, "companyName", "Entreprise"),
        company_logo: item.get("companyLogo").and_then(Value::as_str).map(str::to_string),
        description,
        location: Location::france(non_empty_str(item, "jobGeo", "Remote")),
        salary: SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty()),
        url,
        published_at,
        scraped_at: now,
    }))
}

/// Extracts `JobOffer`s from `RemoteOK`'s public API (`/api`), skipping the leading legal object.
pub fn extract_remoteok_json_offers(
    json_body: &str,
    base_url: &str,
    query: Option<&str>,
) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.as_array() else {
        return Vec::new();
    };
    let tokens = tokenize_query(query, 2);
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_remoteok_item(item, base_url, &tokens, idx, now))
        .take(40)
        .collect()
}

fn parse_remoteok_item(
    item: &Value,
    base_url: &str,
    tokens: &[String],
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = item
        .get("position")
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())?;
    let description = non_empty_html(item, "description", &title);
    let tags = extract_string_tags(item, "tags");
    if !matches_remoteok_tokens(&title, &description, &tags, tokens) {
        return None;
    }
    let sal_min = positive_rounded_u32(item, "salary_min");
    let sal_max = positive_rounded_u32(item, "salary_max");
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
    let published_at = item
        .get("date")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::RemoteOk,
        external_id: value_id_str(item.get("id"), format!("remoteok-{idx}")),
        contract_type: ContractType::parse_loose(&title),
        remote_policy: RemotePolicy::FullRemote,
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: merge_json_skills(tags, &format!("{title} {description}")),
        title,
        company_name: non_empty_str(item, "company", "Entreprise"),
        company_logo: item
            .get("company_logo")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        description,
        location: Location::france(non_empty_str(item, "location", "Remote")),
        salary: SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty()),
        url,
        published_at,
        scraped_at: now,
    }))
}

fn matches_remoteok_tokens(
    title: &str,
    description: &str,
    tags: &[String],
    tokens: &[String],
) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let haystack = format!("{title} {description} {}", tags.join(" ")).to_ascii_lowercase();
    let is_french_generic = tokens
        .iter()
        .all(|t| matches!(t.as_str(), "developpeur" | "développeur" | "ingenieur" | "ingénieur"));
    if is_french_generic {
        ["engineer", "developer", "dev", "software", "programming"]
            .iter()
            .any(|kw| haystack.contains(kw))
    } else {
        tokens.iter().any(|tok| haystack.contains(tok))
    }
}

fn tokenize_query(query: Option<&str>, min_len: usize) -> Vec<String> {
    query
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .filter(|s| s.len() >= min_len)
        .collect()
}

fn non_empty_str(item: &Value, key: &str, default: &str) -> String {
    item.get(key)
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn non_empty_html(item: &Value, key: &str, fallback: &str) -> String {
    item.get(key)
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn positive_rounded_u32(item: &Value, key: &str) -> Option<u32> {
    item.get(key)
        .and_then(Value::as_f64)
        .filter(|v| *v > 0.0)
        .map(|v| v.round() as u32)
}
