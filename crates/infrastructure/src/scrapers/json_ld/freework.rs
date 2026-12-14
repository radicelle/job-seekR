use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{
    ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use serde_json::Value;

use super::common::{
    OfferDraft, build_offer, merge_json_skills, normalize_ws, parse_date_loose, resolve_url,
    strip_html_tags, value_id_str,
};

/// Extracts `JobOffer`s from Free-Work's public JSON API (`/api/job_postings`).
pub fn extract_freework_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed
        .as_array()
        .or_else(|| parsed.get("hydra:member").and_then(Value::as_array))
    else {
        return Vec::new();
    };
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_freework_item(item, base_url, idx, now))
        .collect()
}

fn parse_freework_item(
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
    let description = item
        .get("description")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| title.clone());
    let (company_name, company_logo) = parse_freework_company(item);
    let explicit_skills = parse_freework_skills(item);
    let url = item
        .get("slug")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(
            || base_url.to_string(),
            |slug| resolve_url(base_url, &format!("/fr/tech-it/jobs/{slug}")),
        );
    let published_at = item
        .get("publishedAt")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::FreeWork,
        external_id: value_id_str(item.get("id"), format!("free_work-{idx}")),
        contract_type: parse_freework_contract(item, &title),
        remote_policy: parse_freework_remote(item),
        experience_level: parse_freework_experience(item, &title),
        skills: merge_json_skills(explicit_skills, &format!("{title} {description}")),
        title,
        company_name,
        company_logo,
        description,
        location: parse_freework_location(item),
        salary: parse_freework_salary(item),
        url,
        published_at,
        scraped_at: now,
    }))
}

fn parse_freework_skills(item: &Value) -> Vec<String> {
    item.get("skills")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.get("name").and_then(Value::as_str).map(normalize_ws))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_freework_company(item: &Value) -> (String, Option<String>) {
    let company_obj = item.get("company");
    let name = company_obj
        .and_then(|c| c.get("name"))
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Entreprise".to_string());
    let logo = company_obj
        .and_then(|c| c.get("logo"))
        .and_then(|l| l.get("small").or_else(|| l.get("medium")))
        .and_then(Value::as_str)
        .map(str::to_string);
    (name, logo)
}

fn parse_freework_location(item: &Value) -> Location {
    let loc_obj = item.get("location");
    let city = loc_obj
        .and_then(|l| l.get("locality"))
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "France".to_string());
    let department = loc_obj
        .and_then(|l| l.get("postalCode"))
        .and_then(Value::as_str)
        .and_then(|cp| cp.get(..2))
        .map(str::to_string);
    let region = loc_obj
        .and_then(|l| l.get("adminLevel1"))
        .and_then(Value::as_str)
        .map(str::to_string);
    Location {
        city,
        department,
        region,
        country: "France".to_string(),
    }
}

fn parse_freework_salary(item: &Value) -> Option<SalaryRange> {
    let bound = |annual_key: &str, daily_key: &str| {
        item.get(annual_key)
            .and_then(Value::as_f64)
            .map(|v| v.round().max(0.0) as u32)
            .or_else(|| {
                item.get(daily_key)
                    .and_then(Value::as_f64)
                    .map(|v| (v * 218.0).round().max(0.0) as u32)
            })
    };
    SalaryRange::new(
        bound("minAnnualSalary", "minDailySalary"),
        bound("maxAnnualSalary", "maxDailySalary"),
    )
    .ok()
    .filter(|s| !s.is_empty())
}

fn parse_freework_contract(item: &Value, title: &str) -> ContractType {
    let raw = item
        .get("contracts")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .unwrap_or_default();
    match raw {
        "contractor" => ContractType::Freelance,
        "permanent" => ContractType::Cdi,
        "fixed-term" => ContractType::Cdd,
        "internship" => ContractType::Internship,
        "apprenticeship" => ContractType::Apprenticeship,
        other => ContractType::parse_loose(&format!("{other} {title}")),
    }
}

fn parse_freework_remote(item: &Value) -> RemotePolicy {
    match item.get("remoteMode").and_then(Value::as_str).unwrap_or_default() {
        "full" => RemotePolicy::FullRemote,
        "partial" => RemotePolicy::Hybrid,
        "none" => RemotePolicy::OnSite,
        _ => RemotePolicy::Unspecified,
    }
}

fn parse_freework_experience(item: &Value, title: &str) -> ExperienceLevel {
    match item
        .get("experienceLevel")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "junior" => ExperienceLevel::Junior,
        "intermediate" => ExperienceLevel::Mid,
        "senior" => ExperienceLevel::Senior,
        "lead" => ExperienceLevel::Lead,
        _ => ExperienceLevel::parse_loose(title),
    }
}
