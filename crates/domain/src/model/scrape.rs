use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::platform::Platform;

/// Default Time-To-Live (in days) for scraped job offers and search sessions.
pub const DEFAULT_JOB_TTL_DAYS: i64 = 14;

/// A single search criterion executed during a scrape session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SearchCriterion {
    #[serde(default)]
    pub platforms: Vec<Platform>,
    pub query: Option<String>,
    pub location: Option<String>,
}

/// Persisted search session grouping parallel multi-criteria scrapes with a 2-week TTL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SearchSession {
    pub id: Uuid,
    pub criteria: Vec<SearchCriterion>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Outcome of a scrape attempt on a single French platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScrapeStatus {
    Success,
    Partial,
    Blocked,
    RateLimited,
    Failed,
}

/// Persisted audit record of a platform scrape execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScrapeRun {
    pub id: Uuid,
    #[serde(default)]
    pub search_id: Option<Uuid>,
    pub platform: Platform,
    pub status: ScrapeStatus,
    pub jobs_found: u32,
    pub jobs_upserted: u32,
    pub duration_ms: u64,
    pub error_message: Option<String>,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
}

/// Summary report returned after triggering a scrape across one or more platforms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScrapeTriggerReport {
    #[serde(default)]
    pub search_id: Option<Uuid>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub purged_expired: u32,
    pub total_found: u32,
    pub total_upserted: u32,
    pub runs: Vec<ScrapeRun>,
}

/// Platform status view combining static metadata with live DB counts & last scrape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlatformStatus {
    pub platform: Platform,
    pub display_name: String,
    pub base_url: String,
    pub focus_area: String,
    pub job_count: u64,
    pub last_status: Option<ScrapeStatus>,
    pub last_scraped_at: Option<DateTime<Utc>>,
}

/// Decrypted provider `OAuth2` / API credentials (never serialized to HTTP responses).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCredentials {
    pub client_id: String,
    pub client_secret: String,
}

/// Safe public view of an external provider integration (secrets never exposed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct IntegrationStatus {
    pub provider: String,
    pub display_name: String,
    pub auth_type: String,
    pub connected: bool,
    pub client_id_masked: Option<String>,
    pub docs_url: String,
    pub description: String,
}
