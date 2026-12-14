use chrono::Utc;
use jobseekr_domain::model::job::{ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use scraper::{Html, Selector};
use serde_json::Value;

use super::common::{
    OfferDraft, build_offer, extract_skills, parse_base_salary, parse_date_loose, resolve_url,
    strip_html_tags,
};
use super::html_cards::extract_html_cards;

/// Extracts `JobOffer`s from `schema.org/JobPosting` JSON-LD blocks inside an HTML page,
/// falling back to CSS job-card selectors when JSON-LD is absent.
pub fn extract_jobs_from_html(
    html: &str,
    platform: Platform,
    base_url: &str,
    card_selector: &str,
) -> Vec<JobOffer> {
    let document = Html::parse_document(html);
    let mut offers = extract_json_ld_postings(&document, platform, base_url);
    if offers.is_empty() {
        offers = extract_html_cards(&document, platform, base_url, card_selector);
    }
    offers
}

fn extract_json_ld_postings(document: &Html, platform: Platform, base_url: &str) -> Vec<JobOffer> {
    let Ok(script_sel) = Selector::parse(r#"script[type="application/ld+json"]"#) else {
        return Vec::new();
    };
    let mut offers = Vec::new();
    for script in document.select(&script_sel) {
        let raw = script.text().collect::<String>();
        if let Ok(json) = serde_json::from_str::<Value>(raw.trim()) {
            collect_job_postings(&json, platform, base_url, &mut offers);
        }
    }
    offers
}

fn collect_job_postings(val: &Value, platform: Platform, base_url: &str, out: &mut Vec<JobOffer>) {
    match val {
        Value::Array(items) => {
            for item in items {
                collect_job_postings(item, platform, base_url, out);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                collect_job_postings(graph, platform, base_url, out);
            }
            if is_job_posting(map.get("@type"))
                && let Some(offer) = parse_job_posting_obj(val, platform, base_url)
            {
                out.push(offer);
            }
        }
        _ => {}
    }
}

fn is_job_posting(ty: Option<&Value>) -> bool {
    match ty {
        Some(Value::String(s)) => s.eq_ignore_ascii_case("JobPosting"),
        Some(Value::Array(arr)) => arr
            .iter()
            .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("JobPosting"))),
        _ => false,
    }
}

fn extract_posting_location(obj: &Value) -> Location {
    let address = obj
        .get("jobLocation")
        .and_then(|loc| loc.as_array().and_then(|a| a.first()).or(Some(loc)))
        .and_then(|loc| loc.get("address"));
    let city = address
        .and_then(|a| a.get("addressLocality"))
        .and_then(Value::as_str)
        .unwrap_or("France")
        .trim()
        .to_string();
    let department = address
        .and_then(|a| a.get("postalCode"))
        .and_then(Value::as_str)
        .and_then(|cp| cp.get(..2))
        .map(str::to_string);
    Location {
        city,
        department,
        region: None,
        country: "France".to_string(),
    }
}

fn extract_employment_raw(obj: &Value) -> String {
    obj.get("employmentType")
        .and_then(|v| {
            v.as_str().map(str::to_string).or_else(|| {
                v.as_array()
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
        })
        .unwrap_or_default()
}

fn extract_org_info(obj: &Value) -> (String, Option<String>) {
    let org = obj.get("hiringOrganization");
    let name = org
        .and_then(|o| o.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Entreprise Confidentielle")
        .trim()
        .to_string();
    let logo = org
        .and_then(|o| o.get("logo"))
        .and_then(Value::as_str)
        .map(str::to_string);
    (name, logo)
}

fn parse_job_posting_obj(obj: &Value, platform: Platform, base_url: &str) -> Option<JobOffer> {
    let title = obj.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let (company_name, company_logo) = extract_org_info(obj);
    let description = obj
        .get("description")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| title.clone());
    let employment_raw = extract_employment_raw(obj);
    let remote_raw = obj.get("jobLocationType").and_then(Value::as_str).unwrap_or_default();
    let url = resolve_url(base_url, obj.get("url").and_then(Value::as_str).unwrap_or(base_url));
    let external_id = obj
        .get("identifier")
        .and_then(|id| id.get("value").or(Some(id)))
        .and_then(Value::as_str)
        .map_or_else(|| url.clone(), str::to_string);
    let published_at = obj
        .get("datePosted")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or_else(Utc::now);

    Some(build_offer(OfferDraft {
        platform,
        external_id,
        contract_type: ContractType::parse_loose(&format!("{employment_raw} {title}")),
        remote_policy: RemotePolicy::parse_loose(&format!("{remote_raw} {description}")),
        experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
        skills: extract_skills(&format!("{title} {description}")),
        title,
        company_name,
        company_logo,
        description,
        location: extract_posting_location(obj),
        salary: parse_base_salary(obj.get("baseSalary")),
        url,
        published_at,
        scraped_at: Utc::now(),
    }))
}
