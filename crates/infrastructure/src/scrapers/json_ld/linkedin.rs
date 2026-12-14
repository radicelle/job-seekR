use chrono::{DateTime, Utc};
use jobseekr_domain::model::job::{ContractType, ExperienceLevel, JobOffer, Location, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use scraper::{ElementRef, Html, Selector};

use super::common::{
    OfferDraft, build_offer, extract_dept_from_city, extract_skills, normalize_ws,
    parse_date_loose, resolve_url, select_attr, select_text,
};

struct LinkedInSelectors {
    card: Selector,
    title: Selector,
    company: Selector,
    loc: Selector,
    link: Selector,
    time: Selector,
    img: Selector,
}

impl LinkedInSelectors {
    fn parse() -> Option<Self> {
        Some(Self {
            card: Selector::parse("div.base-search-card, div.job-search-card, li > div.base-card")
                .ok()?,
            title: Selector::parse("h3.base-search-card__title, h3").ok()?,
            company: Selector::parse("h4.base-search-card__subtitle, h4").ok()?,
            loc: Selector::parse("span.job-search-card__location").ok()?,
            link: Selector::parse("a.base-card__full-link[href], a[href]").ok()?,
            time: Selector::parse("time[datetime]").ok()?,
            img: Selector::parse("img").ok()?,
        })
    }
}

/// Extracts `JobOffer`s from `LinkedIn`'s public guest job search HTML fragment.
pub fn extract_linkedin_guest_cards(html: &str, base_url: &str) -> Vec<JobOffer> {
    let document = Html::parse_document(html);
    let Some(sel) = LinkedInSelectors::parse() else {
        return Vec::new();
    };
    let now = Utc::now();
    document
        .select(&sel.card)
        .enumerate()
        .filter_map(|(idx, card)| parse_linkedin_card(&card, &sel, base_url, idx, now))
        .collect()
}

fn parse_linkedin_card(
    card: &ElementRef<'_>,
    sel: &LinkedInSelectors,
    base_url: &str,
    idx: usize,
    now: DateTime<Utc>,
) -> Option<JobOffer> {
    let title = select_text(card, &sel.title)?;
    let company_name = select_text(card, &sel.company).unwrap_or_else(|| "Entreprise".to_string());
    let city = select_text(card, &sel.loc).unwrap_or_else(|| "France".to_string());
    let raw_href = card
        .select(&sel.link)
        .next()
        .and_then(|a| a.value().attr("href"))
        .unwrap_or(base_url);
    let clean_href = raw_href.split('?').next().unwrap_or(raw_href);
    let external_id = extract_linkedin_external_id(card, idx);
    let logo_url = extract_linkedin_logo(card, &sel.img);
    let published_at = select_attr(card, &sel.time, "datetime")
        .and_then(|dt| parse_date_loose(&dt))
        .unwrap_or(now);
    let full_text = normalize_ws(&card.text().collect::<Vec<_>>().join(" "));

    Some(build_offer(OfferDraft {
        platform: Platform::LinkedIn,
        external_id,
        contract_type: ContractType::parse_loose(&format!("{title} {full_text}")),
        remote_policy: RemotePolicy::parse_loose(&format!("{title} {city} {full_text}")),
        experience_level: ExperienceLevel::parse_loose(&title),
        skills: extract_skills(&format!("{title} {full_text}")),
        title,
        company_name,
        company_logo: logo_url,
        description: full_text,
        location: Location {
            department: extract_dept_from_city(&city),
            city,
            region: None,
            country: "France".to_string(),
        },
        salary: None,
        url: resolve_url(base_url, clean_href),
        published_at,
        scraped_at: now,
    }))
}

fn extract_linkedin_external_id(card: &ElementRef<'_>, idx: usize) -> String {
    card.value()
        .attr("data-entity-urn")
        .and_then(|urn| urn.strip_prefix("urn:li:jobPosting:"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| format!("linkedin-card-{idx}"), str::to_string)
}

fn extract_linkedin_logo(card: &ElementRef<'_>, img_sel: &Selector) -> Option<String> {
    card.select(img_sel)
        .next()
        .and_then(|img| {
            img.value()
                .attr("data-delayed-url")
                .or_else(|| img.value().attr("src"))
        })
        .filter(|u| !u.contains("static.licdn.com"))
        .map(str::to_string)
}
