use std::str::FromStr;

use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::SearchCriterion;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub platforms_supported: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorResponse {
    pub error: String,
    pub code: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct JobSearchQueryParams {
    pub q: Option<String>,
    /// Comma-separated platform slugs (e.g. `welcome_to_the_jungle,free_work`)
    pub platforms: Option<String>,
    /// Comma-separated contract types (`cdi,cdd,freelance,internship,apprenticeship`)
    pub contract_types: Option<String>,
    /// Comma-separated remote policies (`full_remote,hybrid,on_site`)
    pub remote_policies: Option<String>,
    /// Comma-separated experience levels (`junior,mid,senior,lead,executive`)
    pub experience_levels: Option<String>,
    pub min_salary_eur: Option<u32>,
    pub max_salary_eur: Option<u32>,
    pub location: Option<String>,
    /// Comma-separated skills
    pub skills: Option<String>,
    pub posted_within_days: Option<u16>,
    pub search_id: Option<Uuid>,
    pub sort_by: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ScrapeRequest {
    pub platforms: Option<Vec<Platform>>,
    pub query: Option<String>,
    pub location: Option<String>,
    #[serde(default)]
    pub criteria: Option<Vec<SearchCriterion>>,
    pub ttl_days: Option<u32>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct HistoryParams {
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeedResponse {
    pub upserted: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConnectIntegrationRequest {
    pub provider: String,
    pub client_id: String,
    pub client_secret: String,
    #[serde(default)]
    pub skip_verify: bool,
}

pub(crate) fn parse_csv<T: FromStr>(raw: Option<String>) -> Vec<T> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| T::from_str(s).ok())
        .collect()
}
