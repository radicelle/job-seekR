use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::errors::DomainError;
use crate::model::job::{ContractType, ExperienceLevel, RemotePolicy};
use crate::model::platform::Platform;

/// Sort order for job search results.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Relevance,
    Newest,
    SalaryDesc,
}

impl SortBy {
    pub const fn all() -> &'static [Self] {
        &[Self::Relevance, Self::Newest, Self::SalaryDesc]
    }
}

/// Generic multi-facet job filter shared between Postgres, Rust backend, and WASM frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default)]
pub struct JobFilter {
    pub query: Option<String>,
    pub platforms: Vec<Platform>,
    pub contract_types: Vec<ContractType>,
    pub remote_policies: Vec<RemotePolicy>,
    pub experience_levels: Vec<ExperienceLevel>,
    pub min_salary_eur: Option<u32>,
    pub max_salary_eur: Option<u32>,
    pub location: Option<String>,
    pub skills: Vec<String>,
    pub posted_within_days: Option<u16>,
    #[serde(default)]
    pub search_id: Option<Uuid>,
    pub sort_by: SortBy,
    pub page: u32,
    pub page_size: u32,
}

impl Default for JobFilter {
    fn default() -> Self {
        Self {
            query: None,
            platforms: Vec::new(),
            contract_types: Vec::new(),
            remote_policies: Vec::new(),
            experience_levels: Vec::new(),
            min_salary_eur: None,
            max_salary_eur: None,
            location: None,
            skills: Vec::new(),
            posted_within_days: None,
            search_id: None,
            sort_by: SortBy::Relevance,
            page: 1,
            page_size: 24,
        }
    }
}

/// Validates invariants on `JobFilter` before executing a search.
pub fn validate_filter(filter: &JobFilter) -> Result<(), DomainError> {
    if filter.page == 0 {
        return Err(DomainError::InvalidFilter {
            reason: "page must be >= 1".to_string(),
        });
    }
    if filter.page_size == 0 || filter.page_size > 100 {
        return Err(DomainError::InvalidFilter {
            reason: "page_size must be between 1 and 100".to_string(),
        });
    }
    if let (Some(min), Some(max)) = (filter.min_salary_eur, filter.max_salary_eur)
        && min > max
    {
        return Err(DomainError::InvalidSalaryRange { min, max });
    }
    Ok(())
}
