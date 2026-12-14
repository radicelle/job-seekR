use std::collections::HashMap;

use crate::model::facets::{FacetBucket, SearchFacets};
use crate::model::job::JobOffer;

/// Computes facet counts across an iterator of `JobOffer` references.
pub fn compute_facets<'a>(offers: impl IntoIterator<Item = &'a JobOffer>) -> SearchFacets {
    let mut platforms: HashMap<&'static str, u64> = HashMap::new();
    let mut contracts: HashMap<&'static str, u64> = HashMap::new();
    let mut remotes: HashMap<&'static str, u64> = HashMap::new();
    let mut levels: HashMap<&'static str, u64> = HashMap::new();
    let mut skills: HashMap<String, u64> = HashMap::new();

    for job in offers {
        *platforms.entry(job.platform.slug()).or_insert(0) += 1;
        *contracts.entry(job.contract_type.slug()).or_insert(0) += 1;
        *remotes.entry(job.remote_policy.slug()).or_insert(0) += 1;
        *levels.entry(job.experience_level.slug()).or_insert(0) += 1;
        for skill in &job.skills {
            let trimmed = skill.trim();
            if !trimmed.is_empty() {
                *skills.entry(trimmed.to_string()).or_insert(0) += 1;
            }
        }
    }

    SearchFacets {
        platforms: sorted_buckets(platforms.into_iter().map(|(k, c)| (k.to_string(), c)), 16),
        contract_types: sorted_buckets(contracts.into_iter().map(|(k, c)| (k.to_string(), c)), 16),
        remote_policies: sorted_buckets(remotes.into_iter().map(|(k, c)| (k.to_string(), c)), 16),
        experience_levels: sorted_buckets(levels.into_iter().map(|(k, c)| (k.to_string(), c)), 16),
        top_skills: sorted_buckets(skills, 15),
    }
}

fn sorted_buckets(
    iter: impl IntoIterator<Item = (String, u64)>,
    limit: usize,
) -> Vec<FacetBucket> {
    let mut buckets: Vec<FacetBucket> = iter
        .into_iter()
        .map(|(key, count)| FacetBucket { key, count })
        .collect();
    buckets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
    buckets.truncate(limit);
    buckets
}
