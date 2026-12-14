use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::platform::Platform;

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
