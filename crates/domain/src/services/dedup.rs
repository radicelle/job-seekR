use std::collections::HashMap;

use crate::model::job::JobOffer;

/// Deduplicates job offers across platforms by `dedup_key()`, retaining the richest record
/// (preferring offers with salary, longer descriptions, and more skills) and merging skills.
pub fn deduplicate_offers(offers: Vec<JobOffer>) -> Vec<JobOffer> {
    let mut by_key: HashMap<String, JobOffer> = HashMap::with_capacity(offers.len());

    for offer in offers {
        let key = offer.dedup_key();
        match by_key.get_mut(&key) {
            Some(existing) => merge_offer(existing, offer),
            None => {
                by_key.insert(key, offer);
            }
        }
    }

    let mut result: Vec<JobOffer> = by_key.into_values().collect();
    result.sort_by_key(|a| std::cmp::Reverse(a.published_at));
    result
}

fn merge_offer(existing: &mut JobOffer, candidate: JobOffer) {
    if existing.salary.is_none_or(|s| s.is_empty())
        && candidate.salary.is_some_and(|s| !s.is_empty())
    {
        existing.salary = candidate.salary;
    }
    if candidate.description.len() > existing.description.len() {
        existing.description = candidate.description;
    }
    if existing.company.logo_url.is_none() && candidate.company.logo_url.is_some() {
        existing.company.logo_url = candidate.company.logo_url;
    }
    for skill in candidate.skills {
        if !existing
            .skills
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&skill))
        {
            existing.skills.push(skill);
        }
    }
    if candidate.published_at > existing.published_at {
        existing.published_at = candidate.published_at;
    }
    if candidate.scraped_at > existing.scraped_at {
        existing.scraped_at = candidate.scraped_at;
    }
}
