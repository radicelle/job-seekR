use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use scraper::{Html, Selector};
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

fn extract_json_ld_postings(
    document: &Html,
    platform: Platform,
    base_url: &str,
) -> Vec<JobOffer> {
    let Ok(script_sel) = Selector::parse(r#"script[type="application/ld+json"]"#) else {
        return Vec::new();
    };

    let mut offers = Vec::new();
    for script in document.select(&script_sel) {
        let raw = script.text().collect::<String>();
        let Ok(json) = serde_json::from_str::<Value>(raw.trim()) else {
            continue;
        };
        collect_job_postings(&json, platform, base_url, &mut offers);
    }
    offers
}

fn collect_job_postings(
    val: &Value,
    platform: Platform,
    base_url: &str,
    out: &mut Vec<JobOffer>,
) {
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

#[allow(clippy::too_many_lines)]
fn parse_job_posting_obj(obj: &Value, platform: Platform, base_url: &str) -> Option<JobOffer> {
    let title = obj.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let company_name = obj
        .get("hiringOrganization")
        .and_then(|o| o.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Entreprise Confidentielle")
        .trim()
        .to_string();

    let company_logo = obj
        .get("hiringOrganization")
        .and_then(|o| o.get("logo"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let description = obj
        .get("description")
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| title.clone());

    let city = obj
        .get("jobLocation")
        .and_then(|loc| loc.as_array().and_then(|a| a.first()).or(Some(loc)))
        .and_then(|loc| loc.get("address"))
        .and_then(|addr| addr.get("addressLocality"))
        .and_then(Value::as_str)
        .unwrap_or("France")
        .trim()
        .to_string();

    let department = obj
        .get("jobLocation")
        .and_then(|loc| loc.as_array().and_then(|a| a.first()).or(Some(loc)))
        .and_then(|loc| loc.get("address"))
        .and_then(|addr| addr.get("postalCode"))
        .and_then(Value::as_str)
        .and_then(|cp| cp.get(..2))
        .map(str::to_string);

    let employment_raw = obj
        .get("employmentType")
        .and_then(|v| {
            v.as_str().map(str::to_string).or_else(|| {
                v.as_array()
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
        })
        .unwrap_or_default();

    let contract_type = ContractType::parse_loose(&format!("{employment_raw} {title}"));

    let remote_raw = obj
        .get("jobLocationType")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let remote_policy = RemotePolicy::parse_loose(&format!("{remote_raw} {description}"));
    let experience_level = ExperienceLevel::parse_loose(&format!("{title} {description}"));

    let salary = parse_base_salary(obj.get("baseSalary"));

    let raw_url = obj
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(base_url);
    let resolved_url = resolve_url(base_url, raw_url);

    let external_id = obj
        .get("identifier")
        .and_then(|id| id.get("value").or(Some(id)))
        .and_then(Value::as_str)
        .map_or_else(|| resolved_url.clone(), str::to_string);

    let published_at = obj
        .get("datePosted")
        .and_then(Value::as_str)
        .and_then(parse_date_loose)
        .unwrap_or_else(Utc::now);

    let skills = extract_skills(&format!("{title} {description}"));

    let mut offer = JobOffer {
        id: JobId::new_random(),
        platform,
        external_id,
        title,
        company: Company {
            name: company_name,
            logo_url: company_logo,
            website: None,
            industry: None,
        },
        description,
        location: Location {
            city,
            department,
            region: None,
            country: "France".to_string(),
        },
        contract_type,
        remote_policy,
        experience_level,
        salary,
        skills,
        url: resolved_url,
        published_at,
        scraped_at: Utc::now(),
        search_id: None,
        search_criteria: None,
        expires_at: None,
    };
    offer.id = JobId::from_dedup_key(&offer.dedup_key());
    Some(offer)
}

fn normalize_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn select_attr(card: &scraper::ElementRef<'_>, sel: &Selector, attr: &str) -> Option<String> {
    card.select(sel)
        .next()
        .and_then(|el| el.value().attr(attr))
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
}

fn select_text(card: &scraper::ElementRef<'_>, sel: &Selector) -> Option<String> {
    card.select(sel)
        .next()
        .map(|el| normalize_ws(&el.text().collect::<String>()))
        .filter(|s| !s.is_empty())
}

fn is_non_location_badge(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    lower.is_empty()
        || matches!(
            lower.as_str(),
            "nouveau"
                | "cdi"
                | "cdd"
                | "freelance"
                | "stage"
                | "alternance"
                | "intérim"
                | "interim"
                | "temps plein"
                | "temps partiel"
                | "télétravail"
                | "teletravail"
        )
        || lower.contains('\u{20AC}')
        || lower.contains("/an")
        || lower.contains("/mois")
        || lower.contains("/jour")
}

fn extract_dept_from_city(city: &str) -> Option<String> {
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

fn split_france_travail_company(raw: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = raw.split(" - ").map(str::trim).collect();
    if parts.len() >= 3 {
        let dept = parts[parts.len() - 2];
        let city = parts[parts.len() - 1];
        if dept.len() == 2 && dept.chars().all(|c| c.is_ascii_alphanumeric()) && !city.is_empty() {
            let company = parts[..parts.len() - 2].join(" - ");
            if !company.is_empty() {
                return Some((company, dept.to_string(), city.to_string()));
            }
        }
    }
    None
}

#[allow(clippy::too_many_lines)]
fn extract_html_cards(
    document: &Html,
    platform: Platform,
    base_url: &str,
    card_selector: &str,
) -> Vec<JobOffer> {
    let Ok(card_sel) = Selector::parse(card_selector) else {
        return Vec::new();
    };
    let Ok(title_sel) = Selector::parse(
        "a.cc-job-offer-list-item__link, h2, h3, a[data-testid='job-title'], .job-title",
    ) else {
        return Vec::new();
    };
    let Ok(company_sel) = Selector::parse(
        "[data-testid='company-name'], .company, .company-name, h2 + p",
    ) else {
        return Vec::new();
    };
    let Ok(loc_sel) = Selector::parse(
        "[data-cy='localisationCard'], [data-testid='job-location'], .location, .city, span.cc-badge",
    ) else {
        return Vec::new();
    };
    let Ok(link_sel) = Selector::parse(
        "a.cc-job-offer-list-item__link[href], a[href*='/emplois/'], a[href]",
    ) else {
        return Vec::new();
    };
    let Ok(hw_title_sel) = Selector::parse("input[name='title']") else {
        return Vec::new();
    };
    let Ok(hw_company_sel) = Selector::parse("input[name='company']") else {
        return Vec::new();
    };
    let Ok(hw_id_sel) = Selector::parse("input[name='offerId']") else {
        return Vec::new();
    };
    let Ok(logo_sel) = Selector::parse("cc-job-offer-logo img, img[alt]") else {
        return Vec::new();
    };

    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, card) in document.select(&card_sel).enumerate() {
        let title = select_attr(&card, &hw_title_sel, "value")
            .or_else(|| select_text(&card, &title_sel));

        let Some(title) = title else {
            continue;
        };

        let mut company_name = select_attr(&card, &hw_company_sel, "value")
            .or_else(|| select_text(&card, &company_sel))
            .or_else(|| select_attr(&card, &logo_sel, "alt"))
            .unwrap_or_else(|| "Entreprise".to_string());

        let logo_url = select_attr(&card, &logo_sel, "src")
            .map(|src| resolve_url(base_url, &src));

        let mut city = if platform == Platform::Meteojob {
            card.select(&loc_sel)
                .map(|el| normalize_ws(&el.text().collect::<String>()))
                .find(|txt| !is_non_location_badge(txt))
                .unwrap_or_else(|| "France".to_string())
        } else {
            select_text(&card, &loc_sel).unwrap_or_else(|| "France".to_string())
        };

        let mut department: Option<String> = None;
        if platform == Platform::FranceTravail
            && let Some((clean_co, dept, clean_city)) = split_france_travail_company(&company_name)
        {
            company_name = clean_co;
            department = Some(dept);
            city = clean_city;
        }
        if department.is_none() {
            department = extract_dept_from_city(&city);
        }

        let href = card
            .select(&link_sel)
            .next()
            .and_then(|a| a.value().attr("href"))
            .unwrap_or(base_url);
        let url = resolve_url(base_url, href);

        let external_id = select_attr(&card, &hw_id_sel, "value")
            .or_else(|| {
                if platform == Platform::Meteojob {
                    href.trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .filter(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()))
                        .map(str::to_string)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| format!("{}-card-{idx}", platform.slug()));

        let full_text = normalize_ws(&card.text().collect::<Vec<_>>().join(" "));
        let contract_type = ContractType::parse_loose(&full_text);
        let remote_policy = RemotePolicy::parse_loose(&full_text);
        let experience_level = ExperienceLevel::parse_loose(&title);
        let skills = extract_skills(&full_text);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform,
            external_id,
            title,
            company: Company {
                name: company_name,
                logo_url,
                website: None,
                industry: None,
            },
            description: full_text,
            location: Location {
                city,
                department,
                region: None,
                country: "France".to_string(),
            },
            contract_type,
            remote_policy,
            experience_level,
            salary: None,
            skills,
            url,
            published_at: now,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }

    offers
}

/// Extracts `JobOffer`s from `LinkedIn`'s public guest job search HTML fragment.
pub fn extract_linkedin_guest_cards(html: &str, base_url: &str) -> Vec<JobOffer> {
    let document = Html::parse_document(html);
    let Ok(card_sel) = Selector::parse("div.base-search-card, div.job-search-card, li > div.base-card") else {
        return Vec::new();
    };
    let Ok(title_sel) = Selector::parse("h3.base-search-card__title, h3") else {
        return Vec::new();
    };
    let Ok(company_sel) = Selector::parse("h4.base-search-card__subtitle, h4") else {
        return Vec::new();
    };
    let Ok(loc_sel) = Selector::parse("span.job-search-card__location") else {
        return Vec::new();
    };
    let Ok(link_sel) = Selector::parse("a.base-card__full-link[href], a[href]") else {
        return Vec::new();
    };
    let Ok(time_sel) = Selector::parse("time[datetime]") else {
        return Vec::new();
    };
    let Ok(img_sel) = Selector::parse("img") else {
        return Vec::new();
    };

    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, card) in document.select(&card_sel).enumerate() {
        let Some(title) = select_text(&card, &title_sel) else {
            continue;
        };

        let company_name = select_text(&card, &company_sel)
            .unwrap_or_else(|| "Entreprise".to_string());

        let city = select_text(&card, &loc_sel).unwrap_or_else(|| "France".to_string());

        let raw_href = card
            .select(&link_sel)
            .next()
            .and_then(|a| a.value().attr("href"))
            .unwrap_or(base_url);
        let clean_href = raw_href.split('?').next().unwrap_or(raw_href);
        let url = resolve_url(base_url, clean_href);

        let external_id = card
            .value()
            .attr("data-entity-urn")
            .and_then(|urn| urn.strip_prefix("urn:li:jobPosting:"))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(|| format!("linkedin-card-{idx}"), str::to_string);

        let logo_url = card
            .select(&img_sel)
            .next()
            .and_then(|img| {
                img.value()
                    .attr("data-delayed-url")
                    .or_else(|| img.value().attr("src"))
            })
            .filter(|u| !u.contains("static.licdn.com"))
            .map(str::to_string);

        let published_at = select_attr(&card, &time_sel, "datetime")
            .and_then(|dt| parse_date_loose(&dt))
            .unwrap_or(now);

        let full_text = normalize_ws(&card.text().collect::<Vec<_>>().join(" "));
        let contract_type = ContractType::parse_loose(&format!("{title} {full_text}"));
        let remote_policy = RemotePolicy::parse_loose(&format!("{title} {city} {full_text}"));
        let experience_level = ExperienceLevel::parse_loose(&title);
        let skills = extract_skills(&format!("{title} {full_text}"));

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::LinkedIn,
            external_id,
            title,
            company: Company {
                name: company_name,
                logo_url,
                website: None,
                industry: None,
            },
            description: full_text,
            location: Location {
                department: extract_dept_from_city(&city),
                city,
                region: None,
                country: "France".to_string(),
            },
            contract_type,
            remote_policy,
            experience_level,
            salary: None,
            skills,
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }

    offers
}

/// Extracts `JobOffer`s from Free-Work's public JSON API (`/api/job_postings`).
#[allow(clippy::too_many_lines)]
pub fn extract_freework_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };

    let items = if let Some(arr) = parsed.as_array() {
        arr
    } else if let Some(arr) = parsed.get("hydra:member").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item
            .get("title")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };

        let external_id = item
            .get("id")
            .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
            .unwrap_or_else(|| format!("free_work-{idx}"));

        let raw_desc = item
            .get("description")
            .and_then(Value::as_str)
            .map(strip_html_tags)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());

        let company_obj = item.get("company");
        let company_name = company_obj
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Entreprise".to_string());
        let company_logo = company_obj
            .and_then(|c| c.get("logo"))
            .and_then(|l| l.get("small").or_else(|| l.get("medium")))
            .and_then(Value::as_str)
            .map(str::to_string);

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

        let min_annual = item
            .get("minAnnualSalary")
            .and_then(Value::as_f64)
            .map(|v| v.round().max(0.0) as u32)
            .or_else(|| {
                item.get("minDailySalary")
                    .and_then(Value::as_f64)
                    .map(|v| (v * 218.0).round().max(0.0) as u32)
            });
        let max_annual = item
            .get("maxAnnualSalary")
            .and_then(Value::as_f64)
            .map(|v| v.round().max(0.0) as u32)
            .or_else(|| {
                item.get("maxDailySalary")
                    .and_then(Value::as_f64)
                    .map(|v| (v * 218.0).round().max(0.0) as u32)
            });
        let salary = SalaryRange::new(min_annual, max_annual)
            .ok()
            .filter(|s| !s.is_empty());

        let contract_raw = item
            .get("contracts")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or_default();
        let contract_type = match contract_raw {
            "contractor" => ContractType::Freelance,
            "permanent" => ContractType::Cdi,
            "fixed-term" => ContractType::Cdd,
            "internship" => ContractType::Internship,
            "apprenticeship" => ContractType::Apprenticeship,
            other => ContractType::parse_loose(&format!("{other} {title}")),
        };

        let remote_policy = match item.get("remoteMode").and_then(Value::as_str).unwrap_or_default() {
            "full" => RemotePolicy::FullRemote,
            "partial" => RemotePolicy::Hybrid,
            "none" => RemotePolicy::OnSite,
            _ => RemotePolicy::Unspecified,
        };

        let experience_level = match item
            .get("experienceLevel")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "junior" => ExperienceLevel::Junior,
            "intermediate" => ExperienceLevel::Mid,
            "senior" => ExperienceLevel::Senior,
            "lead" => ExperienceLevel::Lead,
            _ => ExperienceLevel::parse_loose(&title),
        };

        let mut skills: Vec<String> = item
            .get("skills")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.get("name").and_then(Value::as_str).map(normalize_ws))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        for inferred in extract_skills(&format!("{title} {raw_desc}")) {
            if !skills.iter().any(|s| s.eq_ignore_ascii_case(&inferred)) {
                skills.push(inferred);
            }
        }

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

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::FreeWork,
            external_id,
            title,
            company: Company {
                name: company_name,
                logo_url: company_logo,
                website: None,
                industry: None,
            },
            description: raw_desc,
            location: Location {
                city,
                department,
                region,
                country: "France".to_string(),
            },
            contract_type,
            remote_policy,
            experience_level,
            salary,
            skills,
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }

    offers
}

fn parse_base_salary(val: Option<&Value>) -> Option<SalaryRange> {
    let val = val?.get("value").or(val)?;
    let min = val
        .get("minValue")
        .or_else(|| val.get("value"))
        .and_then(Value::as_f64)
        .map(|v| normalize_annual_eur(v, val.get("unitText").and_then(Value::as_str)));
    let max = val
        .get("maxValue")
        .and_then(Value::as_f64)
        .map(|v| normalize_annual_eur(v, val.get("unitText").and_then(Value::as_str)));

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
    let frag = Html::parse_fragment(input);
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

fn merge_json_skills(explicit: Vec<String>, text: &str) -> Vec<String> {
    let mut skills = explicit;
    for inferred in extract_skills(text) {
        if !skills.iter().any(|s| s.eq_ignore_ascii_case(&inferred)) {
            skills.push(inferred);
        }
    }
    skills
}

fn value_id_str(val: Option<&Value>, fallback: String) -> String {
    val.and_then(|v| {
        v.as_u64()
            .map(|n| n.to_string())
            .or_else(|| v.as_str().map(str::to_string))
    })
    .unwrap_or(fallback)
}

/// Extracts `JobOffer`s from Remotive's public API (`/api/remote-jobs`).
pub fn extract_remotive_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item.get("title").and_then(Value::as_str).map(normalize_ws).filter(|s| !s.is_empty()) else {
            continue;
        };
        let company_name = item
            .get("company_name")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Entreprise".to_string());
        let company_logo = item.get("company_logo").and_then(Value::as_str).map(str::to_string);
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .map(strip_html_tags)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());
        let city = item
            .get("candidate_required_location")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Remote".to_string());
        let job_type = item.get("job_type").and_then(Value::as_str).unwrap_or_default();
        let tags: Vec<String> = item
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str().map(normalize_ws))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let url = item
            .get("url")
            .and_then(Value::as_str)
            .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
        let published_at = item
            .get("publication_date")
            .and_then(Value::as_str)
            .and_then(parse_date_loose)
            .unwrap_or(now);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::Remotive,
            external_id: value_id_str(item.get("id"), format!("remotive-{idx}")),
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: company_logo,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location::france(city),
            contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
            remote_policy: RemotePolicy::FullRemote,
            experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
            salary: None,
            skills: merge_json_skills(tags, &format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }
    offers
}


/// Extracts `JobOffer`s from Arbeitnow's public API (`/api/job-board-api`), filtering by `query` tokens.
#[allow(clippy::too_many_lines)]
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
    let tokens: Vec<String> = query
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .filter(|s| !s.is_empty())
        .collect();
    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item.get("title").and_then(Value::as_str).map(normalize_ws).filter(|s| !s.is_empty()) else {
            continue;
        };
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .map(strip_html_tags)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());
        let tags: Vec<String> = item
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str().map(normalize_ws))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        if !tokens.is_empty() {
            let haystack = format!("{title} {description} {}", tags.join(" ")).to_ascii_lowercase();
            if !tokens.iter().any(|tok| haystack.contains(tok)) {
                continue;
            }
        }

        let company_name = item
            .get("company_name")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Entreprise".to_string());
        let city = item
            .get("location")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Remote".to_string());
        let is_remote = item.get("remote").and_then(Value::as_bool).unwrap_or(false);
        let job_type = item
            .get("job_types")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or_default();
        let url = item
            .get("url")
            .and_then(Value::as_str)
            .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
        let published_at = item
            .get("created_at")
            .and_then(Value::as_i64)
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
            .unwrap_or(now);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::Arbeitnow,
            external_id: value_id_str(item.get("slug"), format!("arbeitnow-{idx}")),
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: None,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location::france(city),
            contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
            remote_policy: if is_remote {
                RemotePolicy::FullRemote
            } else {
                RemotePolicy::OnSite
            },
            experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
            salary: None,
            skills: merge_json_skills(tags, &format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
        if offers.len() >= 30 {
            break;
        }
    }
    offers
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
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item.get("jobTitle").and_then(Value::as_str).map(normalize_ws).filter(|s| !s.is_empty()) else {
            continue;
        };
        let company_name = item
            .get("companyName")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Entreprise".to_string());
        let company_logo = item.get("companyLogo").and_then(Value::as_str).map(str::to_string);
        let description = item
            .get("jobExcerpt")
            .and_then(Value::as_str)
            .map(strip_html_tags)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());
        let city = item
            .get("jobGeo")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Remote".to_string());
        let job_type = item
            .get("jobType")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or_default();
        let job_level = item.get("jobLevel").and_then(Value::as_str).unwrap_or_default();
        let sal_min = item.get("annualSalaryMin").and_then(Value::as_f64).map(|v| v.round().max(0.0) as u32);
        let sal_max = item.get("annualSalaryMax").and_then(Value::as_f64).map(|v| v.round().max(0.0) as u32);
        let salary = SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty());
        let url = item
            .get("url")
            .and_then(Value::as_str)
            .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
        let published_at = item
            .get("pubDate")
            .and_then(Value::as_str)
            .and_then(parse_date_loose)
            .unwrap_or(now);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::Jobicy,
            external_id: value_id_str(item.get("id"), format!("jobicy-{idx}")),
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: company_logo,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location::france(city),
            contract_type: ContractType::parse_loose(&format!("{job_type} {title}")),
            remote_policy: RemotePolicy::FullRemote,
            experience_level: ExperienceLevel::parse_loose(&format!("{job_level} {title}")),
            salary,
            skills: extract_skills(&format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }
    offers
}


/// Extracts `JobOffer`s from Adzuna's official French API (`/v1/api/jobs/fr/search/1`).
pub fn extract_adzuna_json_offers(json_body: &str, base_url: &str) -> Vec<JobOffer> {
    let Ok(parsed) = serde_json::from_str::<Value>(json_body) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item.get("title").and_then(Value::as_str).map(strip_html_tags).filter(|s| !s.is_empty()) else {
            continue;
        };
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
        let city = item
            .get("location")
            .and_then(|l| l.get("display_name"))
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "France".to_string());
        let contract_raw = item.get("contract_type").and_then(Value::as_str).unwrap_or_default();
        let sal_min = item.get("salary_min").and_then(Value::as_f64).map(|v| v.round().max(0.0) as u32);
        let sal_max = item.get("salary_max").and_then(Value::as_f64).map(|v| v.round().max(0.0) as u32);
        let salary = SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty());
        let url = item
            .get("redirect_url")
            .and_then(Value::as_str)
            .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
        let published_at = item
            .get("created")
            .and_then(Value::as_str)
            .and_then(parse_date_loose)
            .unwrap_or(now);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::Adzuna,
            external_id: value_id_str(item.get("id"), format!("adzuna-{idx}")),
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: None,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location {
                department: extract_dept_from_city(&city),
                city,
                region: None,
                country: "France".to_string(),
            },
            contract_type: ContractType::parse_loose(&format!("{contract_raw} {title}")),
            remote_policy: RemotePolicy::parse_loose(&format!("{title} {description}")),
            experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
            salary,
            skills: extract_skills(&format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }
    offers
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
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item.get("intitule").and_then(Value::as_str).map(normalize_ws).filter(|s| !s.is_empty()) else {
            continue;
        };
        let id_str = value_id_str(item.get("id"), format!("ft-v2-{idx}"));
        let company_name = item
            .get("entreprise")
            .and_then(|e| e.get("nom"))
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
        let contract_raw = item.get("typeContrat").and_then(Value::as_str).unwrap_or_default();
        let explicit_skills: Vec<String> = item
            .get("competences")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("libelle").and_then(Value::as_str).map(normalize_ws))
                    .filter(|s| !s.is_empty())
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();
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

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::FranceTravail,
            external_id: id_str,
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: None,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location {
                city,
                department,
                region: None,
                country: "France".to_string(),
            },
            contract_type: ContractType::parse_loose(&format!("{contract_raw} {title}")),
            remote_policy: RemotePolicy::parse_loose(&format!("{title} {description}")),
            experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
            salary: None,
            skills: merge_json_skills(explicit_skills, &format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
    }
    offers
}

/// Extracts `JobOffer`s from `RemoteOK`'s public API (`/api`), skipping the leading legal object.
#[allow(clippy::too_many_lines)]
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
    let tokens: Vec<String> = query
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .filter(|s| s.len() >= 2)
        .collect();
    let now = Utc::now();
    let mut offers = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        let Some(title) = item
            .get("position")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .map(strip_html_tags)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| title.clone());
        let tags: Vec<String> = item
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str().map(normalize_ws))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        if !tokens.is_empty() {
            let haystack = format!("{title} {description} {}", tags.join(" ")).to_ascii_lowercase();
            let is_french_generic = tokens
                .iter()
                .all(|t| matches!(t.as_str(), "developpeur" | "développeur" | "ingenieur" | "ingénieur"));
            let matched = if is_french_generic {
                haystack.contains("engineer")
                    || haystack.contains("developer")
                    || haystack.contains("dev")
                    || haystack.contains("software")
                    || haystack.contains("programming")
            } else {
                tokens.iter().any(|tok| haystack.contains(tok))
            };
            if !matched {
                continue;
            }
        }

        let company_name = item
            .get("company")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Entreprise".to_string());
        let company_logo = item
            .get("company_logo")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let city = item
            .get("location")
            .and_then(Value::as_str)
            .map(normalize_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Remote".to_string());
        let sal_min = item
            .get("salary_min")
            .and_then(Value::as_f64)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let sal_max = item
            .get("salary_max")
            .and_then(Value::as_f64)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let salary = SalaryRange::new(sal_min, sal_max).ok().filter(|s| !s.is_empty());
        let url = item
            .get("url")
            .and_then(Value::as_str)
            .map_or_else(|| base_url.to_string(), |u| resolve_url(base_url, u));
        let published_at = item
            .get("date")
            .and_then(Value::as_str)
            .and_then(parse_date_loose)
            .unwrap_or(now);

        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform: Platform::RemoteOk,
            external_id: value_id_str(item.get("id"), format!("remoteok-{idx}")),
            title: title.clone(),
            company: Company {
                name: company_name,
                logo_url: company_logo,
                website: None,
                industry: None,
            },
            description: description.clone(),
            location: Location::france(city),
            contract_type: ContractType::parse_loose(&title),
            remote_policy: RemotePolicy::FullRemote,
            experience_level: ExperienceLevel::parse_loose(&format!("{title} {description}")),
            salary,
            skills: merge_json_skills(tags, &format!("{title} {description}")),
            url,
            published_at,
            scraped_at: now,
            search_id: None,
            search_criteria: None,
            expires_at: None,
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offers.push(offer);
        if offers.len() >= 40 {
            break;
        }
    }
    offers
}
