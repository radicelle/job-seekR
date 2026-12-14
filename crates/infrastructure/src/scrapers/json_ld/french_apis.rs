use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{
    ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use serde_json::Value;

use super::common::{
    OfferDraft, build_offer, extract_dept_from_city, extract_skills, merge_json_skills,
    normalize_ws, parse_date_loose, resolve_url, strip_html_tags, value_id_str,
};

/// Extracts `JobOffer`s from Adzuna's official French API (`/v1/api/jobs/fr/search/1`).
pub fn extract_adzuna_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_adzuna_item(item, base_url, idx, now))
        .collect()
}

fn parse_adzuna_item(
    item: &Value,
    base_url: &str,
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())?;
    let company_name = item
        .get("company")
        .and_then(|c| c.get("display_name"))
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Entreprise".to_string());
    let description = item
        .get("description")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| title.clone());
    let contract_raw = item.get("contract_type").and_then(Value::as_str).unwrap_or_default();
    let url = item
        .get("redirect_url")
        .and_then(Value::as_str)
        .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
    let published_at = item
        .get("created")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::Adzuna,
        external_id: value_id_str(item.get("id"), format!("adzuna-{idx}")),
        contract_type: ContractType::parse_loose(&format!("{contract_raw} {title}")),
        remote_policy: RemotePolicy::parse_loose(&format!("{title} {description}")),
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: extract_skills(&format!("{title} {description}")),
        title,
        company_name,
        company_logo: None,
        description,
        location: parse_adzuna_location(item),
        salary: parse_adzuna_salary(item),
        url,
        published_at,
        scraped_at: now,
    }))
}

fn parse_adzuna_location(item: &Value) -> Location {
    let city = item
        .get("location")
        .and_then(|l| l.get("display_name"))
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "France".to_string());
    Location {
        department: extract_dept_from_city(&city),
        city,
        region: None,
        country: "France".to_string(),
    }
}

fn parse_adzuna_salary(item: &Value) -> Option<SalaryRange> {
    let sal_min = item
        .get("salary_min")
        .and_then(Value::as_f64)
        .map(|v| v.round().max(0.0) as u32);
    let sal_max = item
        .get("salary_max")
        .and_then(Value::as_f64)
        .map(|v| v.round().max(0.0) as u32);
    SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty())
}

/// Extracts `JobOffer`s from France Travail's official API v2 (`/partenaire/offresdemploi/v2/offres/search`).
pub fn extract_france_travail_v2_json_offers(json_body: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("resultats").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| parse_ft_v2_item(item, idx, now))
        .collect()
}

fn parse_ft_v2_item(item: &Value, idx: usize, now: DateTime<Utc>) -> Option<JobOffer> {
    let title = item
        .get("intitule")
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())?;
    let id_str = value_id_str(item.get("id"), format!("ft-v2-{idx}"));
    let company_name = parse_ft_company(item);
    let description = item
        .get("description")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| title.clone());
    let location = parse_ft_location(item);
    let contract_raw = item.get("typeContrat").and_then(Value::as_str).unwrap_or_default();
    let url = item
        .get("origineOffre")
        .and_then(|o| o.get("urlOrigine"))
        .and_then(Value::as_str)
        .map_or_else(
            || format!("https://candidat.francetravail.fr/offres/recherche/detail/{id_str}"),
            str::to_string,
        );
    let published_at = item
        .get("dateCreation")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or(now);

    Some(build_offer(OfferDraft {
        platform: Platform::FranceTravail,
        external_id: id_str,
        contract_type: ContractType::parse_loose(&format!("{contract_raw} {title}")),
        remote_policy: RemotePolicy::parse_loose(&format!("{title} {description}")),
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: merge_json_skills(parse_ft_competences(item), &format!("{title} {description}")),
        title,
        company_name,
        company_logo: None,
        description,
        location,
        salary: None,
        url,
        published_at,
        scraped_at: now,
    }))
}

fn parse_ft_company(item: &Value) -> String {
    item.get("entreprise")
        .and_then(|e| e.get("nom"))
        .and_then(Value::as_str)
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Entreprise".to_string())
}

fn parse_ft_location(item: &Value) -> Location {
    let raw_loc = item
        .get("lieuTravail")
        .and_then(|l| l.get("libelle"))
        .and_then(Value::as_str)
        .map_or_else(|| "France".to_string(), normalize_ws);
    let (department, city) = if let Some((dept, c)) = raw_loc.split_once(" - ") {
        (Some(dept.trim().to_string()), c.trim().to_string())
    } else {
        (extract_dept_from_city(&raw_loc), raw_loc)
    };
    Location {
        city,
        department,
        region: None,
        country: "France".to_string(),
    }
}

fn parse_ft_competences(item: &Value) -> Vec<String> {
    item.get("competences")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.get("libelle").and_then(Value::as_str).map(normalize_ws))
                .filter(|s| !s.is_empty())
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}
