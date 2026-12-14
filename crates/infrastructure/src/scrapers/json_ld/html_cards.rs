use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use scraper::{ElementRef, Html, Selector};

use super::common::{
    OfferDraft, build_offer, extract_dept_from_city, extract_skills, normalize_ws, resolve_url,
    select_attr, select_text,
};

struct CardSelectors {
    card: Selector,
    title: Selector,
    company: Selector,
    loc: Selector,
    link: Selector,
    hw_title: Selector,
    hw_company: Selector,
    hw_id: Selector,
    logo: Selector,
}

impl CardSelectors {
    fn parse(card_selector: &str) -> Option<Self> {
        Some(Self {
            card: Selector::parse(card_selector).ok()?,
            title: Selector::parse(
                "a.cc-job-offer-list-item__link, h2, h3, a[data-testid='job-title'], .job-title",
            )
            .ok()?,
            company: Selector::parse("[data-testid='company-name'], .company, .company-name, h2 + p")
                .ok()?,
            loc: Selector::parse(
                "[data-cy='localisationCard'], [data-testid='job-location'], .location, .city, span.cc-badge",
            )
            .ok()?,
            link: Selector::parse(
                "a.cc-job-offer-list-item__link[href], a[href*='/emplois/'], a[href]",
            )
            .ok()?,
            hw_title: Selector::parse("input[name='title']").ok()?,
            hw_company: Selector::parse("input[name='company']").ok()?,
            hw_id: Selector::parse("input[name='offerId']").ok()?,
            logo: Selector::parse("cc-job-offer-logo img, img[alt]").ok()?,
        })
    }
}

pub(crate) fn extract_html_cards(
    document: &Html,
    platform: Platform,
    base_url: &str,
    card_selector: &str,
) -> Vec<JobOffer> {
    let Some(sel) = CardSelectors::parse(card_selector) else {
        return Vec::new();
    };
    let now = Utc::now();
    document
        .select(&sel.card)
        .enumerate()
        .filter_map(|(idx, card)| parse_html_card(&card, &sel, platform, base_url, idx, now))
        .collect()
}

fn parse_html_card(
    card: &ElementRef<'_>,
    sel: &CardSelectors,
    platform: Platform,
    base_url: &str,
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = select_attr(card, &sel.hw_title, "value").or_else(|| select_text(card, &sel.title))?;
    let raw_company = select_attr(card, &sel.hw_company, "value")
        .or_else(|| select_text(card, &sel.company))
        .or_else(|| select_attr(card, &sel.logo, "alt"))
        .unwrap_or_else(|| "Entreprise".to_string());
    let (company_name, location) = resolve_card_company_and_loc(card, sel, platform, raw_company);
    let href = card
        .select(&sel.link)
        .next()
        .and_then(|a| a.value().attr("href"))
        .unwrap_or(base_url);
    let external_id = resolve_card_external_id(card, sel, platform, href, idx);
    let full_text = normalize_ws(&card.text().collect::<Vec<_>>().join(" "));

    Some(build_offer(OfferDraft {
        platform,
        external_id,
        contract_type: ContractType::parse_loose(&full_text),
        remote_policy: RemotePolicy::parse_loose(&full_text),
        experience_level: ExperienceLevel::parse_loose(&title),
        skills: extract_skills(&full_text),
        title,
        company_name,
        company_logo: select_attr(card, &sel.logo, "src").map(|s| resolve_url(base_url, &s)),
        description: full_text,
        location,
        salary: None,
        url: resolve_url(base_url, href),
        published_at: now,
        scraped_at: now,
    }))
}

fn resolve_card_company_and_loc(
    card: &ElementRef<'_>,
    sel: &CardSelectors,
    platform: Platform,
    mut company_name: String,
) -> (String, Location) {
    let mut city = if platform == Platform::Meteojob {
        card.select(&sel.loc)
            .map(|el| normalize_ws(&el.text().collect::<String>()))
            .find(|txt| !is_non_location_badge(txt))
            .unwrap_or_else(|| "France".to_string())
    } else {
        select_text(card, &sel.loc).unwrap_or_else(|| "France".to_string())
    };
    let mut department = None;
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
    (
        company_name,
        Location {
            city,
            department,
            region: None,
            country: "France".to_string(),
        },
    )
}

fn resolve_card_external_id(
    card: &ElementRef<'_>,
    sel: &CardSelectors,
    platform: Platform,
    href: &str,
    idx: usize,
) -> String {
    select_attr(card, &sel.hw_id, "value")
        .or_else(|| {
            (platform == Platform::Meteojob).then(|| {
                href.trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .filter(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()))
                    .map(str::to_string)
            })?
        })
        .unwrap_or_else(|| format!("{}-card-{idx}", platform.slug()))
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
