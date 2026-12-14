use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use uuid::Uuid;

use crate::errors::DomainError;
use crate::model::platform::Platform;
use crate::model::scrape::SearchCriterion;

/// Strongly-typed identifier for a `JobOffer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct JobId(pub Uuid);

impl JobId {
    /// Generates a deterministic `UUIDv5` from a deduplication key so repeated scrapes
    /// of the same listing preserve identity.
    pub fn from_dedup_key(dedup_key: &str) -> Self {
        Self(Uuid::new_v5(&Uuid::NAMESPACE_URL, dedup_key.as_bytes()))
    }

    pub fn new_random() -> Self {
        Self(Uuid::new_v4())
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// French employment contract categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ContractType {
    Cdi,
    Cdd,
    Freelance,
    Internship,
    Apprenticeship,
}

impl ContractType {
    pub const fn all() -> &'static [Self] {
        &[
            Self::Cdi,
            Self::Cdd,
            Self::Freelance,
            Self::Internship,
            Self::Apprenticeship,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Cdi => "cdi",
            Self::Cdd => "cdd",
            Self::Freelance => "freelance",
            Self::Internship => "internship",
            Self::Apprenticeship => "apprenticeship",
        }
    }

    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Cdi => "CDI",
            Self::Cdd => "CDD",
            Self::Freelance => "Freelance",
            Self::Internship => "Stage",
            Self::Apprenticeship => "Alternance",
        }
    }

    /// Normalizes common French & schema.org contract strings.
    pub fn parse_loose(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("freelance")
            || lower.contains("indépendant")
            || lower.contains("independant")
            || lower.contains("contractor")
            || lower.contains("portage")
        {
            Self::Freelance
        } else if lower.contains("alternance")
            || lower.contains("apprentissage")
            || lower.contains("apprentice")
        {
            Self::Apprenticeship
        } else if lower.contains("stage") || lower.contains("intern") {
            Self::Internship
        } else if lower.contains("cdd")
            || lower.contains("temporary")
            || lower.contains("fixed")
            || lower.contains("déterminée")
        {
            Self::Cdd
        } else {
            Self::Cdi
        }
    }
}

impl fmt::Display for ContractType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for ContractType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cdi" => Ok(Self::Cdi),
            "cdd" => Ok(Self::Cdd),
            "freelance" => Ok(Self::Freelance),
            "internship" | "stage" => Ok(Self::Internship),
            "apprenticeship" | "alternance" => Ok(Self::Apprenticeship),
            other => Err(DomainError::InvalidFilter {
                reason: format!("unknown contract type: {other}"),
            }),
        }
    }
}

/// Remote work policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RemotePolicy {
    FullRemote,
    Hybrid,
    OnSite,
    Unspecified,
}

impl RemotePolicy {
    pub const fn all() -> &'static [Self] {
        &[
            Self::FullRemote,
            Self::Hybrid,
            Self::OnSite,
            Self::Unspecified,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::FullRemote => "full_remote",
            Self::Hybrid => "hybrid",
            Self::OnSite => "on_site",
            Self::Unspecified => "unspecified",
        }
    }

    pub fn parse_loose(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("full")
            || lower.contains("100%")
            || lower.contains("total")
            || lower.contains("telecommute")
        {
            Self::FullRemote
        } else if lower.contains("hybrid")
            || lower.contains("hybride")
            || lower.contains("partiel")
            || lower.contains("télétravail")
            || lower.contains("teletravail")
        {
            Self::Hybrid
        } else if lower.contains("présentiel")
            || lower.contains("presentiel")
            || lower.contains("on_site")
            || lower.contains("onsite")
            || lower.contains("sur site")
        {
            Self::OnSite
        } else {
            Self::Unspecified
        }
    }
}

impl fmt::Display for RemotePolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for RemotePolicy {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "full_remote" => Ok(Self::FullRemote),
            "hybrid" => Ok(Self::Hybrid),
            "on_site" => Ok(Self::OnSite),
            "unspecified" => Ok(Self::Unspecified),
            other => Err(DomainError::InvalidFilter {
                reason: format!("unknown remote policy: {other}"),
            }),
        }
    }
}

/// Seniority / experience level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ExperienceLevel {
    Junior,
    Mid,
    Senior,
    Lead,
    Executive,
    Unspecified,
}

impl ExperienceLevel {
    pub const fn all() -> &'static [Self] {
        &[
            Self::Junior,
            Self::Mid,
            Self::Senior,
            Self::Lead,
            Self::Executive,
            Self::Unspecified,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Junior => "junior",
            Self::Mid => "mid",
            Self::Senior => "senior",
            Self::Lead => "lead",
            Self::Executive => "executive",
            Self::Unspecified => "unspecified",
        }
    }

    pub fn parse_loose(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("directeur") || lower.contains("vp") || lower.contains("executive") {
            Self::Executive
        } else if lower.contains("lead")
            || lower.contains("principal")
            || lower.contains("staff")
            || lower.contains("architect")
        {
            Self::Lead
        } else if lower.contains("senior") || lower.contains("confirmé") || lower.contains("expérimenté") {
            Self::Senior
        } else if lower.contains("junior") || lower.contains("débutant") || lower.contains("entry") {
            Self::Junior
        } else if lower.contains("mid") || lower.contains("intermédiaire") {
            Self::Mid
        } else {
            Self::Unspecified
        }
    }
}

impl fmt::Display for ExperienceLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for ExperienceLevel {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "junior" => Ok(Self::Junior),
            "mid" => Ok(Self::Mid),
            "senior" => Ok(Self::Senior),
            "lead" => Ok(Self::Lead),
            "executive" => Ok(Self::Executive),
            "unspecified" => Ok(Self::Unspecified),
            other => Err(DomainError::InvalidFilter {
                reason: format!("unknown experience level: {other}"),
            }),
        }
    }
}

/// Annual gross salary range in EUR. Enforces `min_eur <= max_eur` when both are present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SalaryRange {
    pub min_eur: Option<u32>,
    pub max_eur: Option<u32>,
}

impl SalaryRange {
    pub fn new(min_eur: Option<u32>, max_eur: Option<u32>) -> Result<Self, DomainError> {
        if let (Some(min), Some(max)) = (min_eur, max_eur)
            && min > max
        {
            return Err(DomainError::InvalidSalaryRange { min, max });
        }
        Ok(Self { min_eur, max_eur })
    }

    pub fn midpoint_eur(&self) -> Option<u32> {
        match (self.min_eur, self.max_eur) {
            (Some(min), Some(max)) => Some(min.saturating_add(max) / 2),
            (Some(min), None) => Some(min),
            (None, Some(max)) => Some(max),
            (None, None) => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min_eur.is_none() && self.max_eur.is_none()
    }
}

/// Geographic location in France.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Location {
    pub city: String,
    pub department: Option<String>,
    pub region: Option<String>,
    pub country: String,
}

impl Location {
    pub fn france(city: impl Into<String>) -> Self {
        Self {
            city: city.into(),
            department: None,
            region: None,
            country: "France".to_string(),
        }
    }
}

/// Hiring company details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Company {
    pub name: String,
    pub logo_url: Option<String>,
    pub website: Option<String>,
    pub industry: Option<String>,
}

/// Core aggregate root representing a normalized job offer from a French pure-player platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct JobOffer {
    pub id: JobId,
    pub platform: Platform,
    pub external_id: String,
    pub title: String,
    pub company: Company,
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
    #[serde(default)]
    pub search_id: Option<Uuid>,
    #[serde(default)]
    pub search_criteria: Option<SearchCriterion>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

impl JobOffer {
    /// Deterministic deduplication key based on normalized company, title, and city.
    pub fn dedup_key(&self) -> String {
        let company = normalize_key_part(&self.company.name);
        let title = normalize_key_part(&self.title);
        let city = normalize_key_part(&self.location.city);
        format!("{company}::{title}::{city}")
    }
}

fn normalize_key_part(input: &str) -> String {
    input
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
}
