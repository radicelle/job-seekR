use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use scraper::Selector;
use serde_json::Value;

const KNOWN_SKILLS: &[&str] = &[
    "Rust",
    "TypeScript",
    "JavaScript",
    "React",
    "PostgreSQL",
    "Docker",
    "Kubernetes",
    "Python",
    "Go",
    "Java",
    "AWS",
    "GCP",
    "Terraform",
    "GraphQL",
    "Axum",
    "Tokio",
    "WebAssembly",
    "Playwright",
    "Linux",
    "Kafka",
];

pub(crate) struct OfferDraft {
    pub platform: Platform,
    pub external_id: String,
    pub title: String,
    pub company_name: String,
    pub company_logo: Option<String>,
    pub description: String,
    pub location: Location,
    pub contract_type: ContractType,
    pub remote_policy: RemotePolicy,
    pub experience_level: ExperienceLevel,
    pub salary: Option<SalaryRange>,
    pub skills: Vec<String>,
    pub url: String,
    pub published_at: DateTime<Utc>,
    pub scraped_at: DateTime<Utc>,
}

pub(crate) fn build_offer(draft: OfferDraft) -> JobOffer {
    let mut offer = JobOffer {
        id: JobId::new_random(),
        platform: draft.platform,
        external_id: draft.external_id,
        title: draft.title,
        company: Company {
            name: draft.company_name,
            logo_url: draft.company_logo,
            website: None,
            industry: None,
        },
        description: draft.description,
        location: draft.location,
        contract_type: draft.contract_type,
        remote_policy: draft.remote_policy,
        experience_level: draft.experience_level,
        salary: draft.salary,
        skills: draft.skills,
        url: draft.url,
        published_at: draft.published_at,
        scraped_at: draft.scraped_at,
        search_id: None,
        search_criteria: None,
        expires_at: None,
    };
    offer.id = JobId::from_dedup_key(&offer.dedup_key());
    offer
}

pub(crate) fn normalize_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn select_attr(
    card: &scraper::ElementRef<'_>,
    sel: &Selector,
    attr: &str,
) -> Option<String> {
    card.select(sel)
        .next()
        .and_then(|el| el.value().attr(attr))
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
}

pub(crate) fn select_text(card: &scraper::ElementRef<'_>, sel: &Selector) -> Option<String> {
    card.select(sel)
        .next()
        .map(|el| normalize_ws(&el.text().collect::<String>()))
        .filter(|s| !s.is_empty())
}

pub(crate) fn extract_dept_from_city(city: &str) -> Option<String> {
    let trimmed = city.trim();
    if let Some(open) = trimmed.rfind('(')
        && let Some(close) = trimmed[open + 1..].find(')')
    {
        let code = trimmed[open + 1..open + 1 + close].trim();
        if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(code.to_string());
        }
    }
    if let Some((_, tail)) = trimmed.rsplit_once(" - ") {
        let code = tail.trim();
        if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(code.to_string());
        }
    }
    None
}

pub(crate) fn parse_base_salary(val: Option<&Value>) -> Option<SalaryRange> {
    let val = val?.get("value").or(val)?;
    let unit = val.get("unitText").and_then(Value::as_str);
    let min = val
        .get("minValue")
        .or_else(|| val.get("value"))
        .and_then(Value::as_f64)
        .map(|v| normalize_annual_eur(v, unit));
    let max = val
        .get("maxValue")
        .and_then(Value::as_f64)
        .map(|v| normalize_annual_eur(v, unit));

    SalaryRange::new(min, max).ok().filter(|s| !s.is_empty())
}

fn normalize_annual_eur(value: f64, unit: Option<&str>) -> u32 {
    let mult = match unit.unwrap_or("YEAR").to_ascii_uppercase().as_str() {
        "MONTH" => 12.0,
        "DAY" => 218.0,
        "HOUR" => 1607.0,
        _ => 1.0,
    };
    (value * mult).round().max(0.0) as u32
}

pub(crate) fn parse_date_loose(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(raw.get(..10)?, "%Y-%m-%d") {
        return date
            .and_hms_opt(12, 0, 0)
            .map(|ndt| DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc));
    }
    None
}

pub(crate) fn strip_html_tags(input: &str) -> String {
    let frag = scraper::Html::parse_fragment(input);
    frag.root_element()
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn extract_skills(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    KNOWN_SKILLS
        .iter()
        .filter(|skill| lower.contains(&skill.to_ascii_lowercase()))
        .map(|s| (*s).to_string())
        .collect()
}

pub(crate) fn resolve_url(base_url: &str, path_or_url: &str) -> String {
    if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
        return path_or_url.to_string();
    }
    url::Url::parse(base_url)
        .and_then(|b| b.join(path_or_url))
        .map_or_else(|_| base_url.to_string(), |u| u.to_string())
}

pub(crate) fn merge_json_skills(explicit: Vec<String>, text: &str) -> Vec<String> {
    let mut skills = explicit;
    for inferred in extract_skills(text) {
        if !skills.iter().any(|s| s.eq_ignore_ascii_case(&inferred)) {
            skills.push(inferred);
        }
    }
    skills
}

pub(crate) fn value_id_str(val: Option<&Value>, fallback: String) -> String {
    val.and_then(|v| {
        v.as_u64()
            .map(|n| n.to_string())
            .or_else(|| v.as_str().map(str::to_string))
    })
    .unwrap_or(fallback)
}

pub(crate) fn extract_string_tags(item: &Value, key: &str) -> Vec<String> {
    item.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.as_str().map(normalize_ws))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}
