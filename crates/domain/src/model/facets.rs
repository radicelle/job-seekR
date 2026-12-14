use serde::{Deserialize, Serialize};

use crate::model::job::{ContractType, ExperienceLevel, JobOffer, RemotePolicy};
use crate::model::platform::{Platform, PlatformInfo};

/// Count bucket for a facet value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FacetBucket {
    pub key: String,
    pub count: u64,
}

/// Aggregated facets computed across matching job offers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SearchFacets {
    pub platforms: Vec<FacetBucket>,
    pub contract_types: Vec<FacetBucket>,
    pub remote_policies: Vec<FacetBucket>,
    pub experience_levels: Vec<FacetBucket>,
    pub top_skills: Vec<FacetBucket>,
}

/// Paginated search response returned by both the API and the WASM DDD engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct JobSearchResponse {
    pub items: Vec<JobOffer>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
    pub facets: SearchFacets,
    pub elapsed_ms: u64,
}

/// Static domain metadata exposed to the frontend via `OpenAPI` & WASM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DomainMetadata {
    pub platforms: Vec<PlatformInfo>,
    pub contract_types: Vec<ContractType>,
    pub remote_policies: Vec<RemotePolicy>,
    pub experience_levels: Vec<ExperienceLevel>,
}

impl DomainMetadata {
    pub fn current() -> Self {
        Self {
            platforms: Platform::all().iter().map(|p| p.info()).collect(),
            contract_types: ContractType::all().to_vec(),
            remote_policies: RemotePolicy::all().to_vec(),
            experience_levels: ExperienceLevel::all().to_vec(),
        }
    }
}
