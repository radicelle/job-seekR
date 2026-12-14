use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::errors::DomainError;
use crate::model::facets::JobSearchResponse;
use crate::model::filter::JobFilter;
use crate::model::job::{JobId, JobOffer};
use crate::model::platform::Platform;
use crate::model::scrape::{
    IntegrationStatus, PlatformStatus, ProviderCredentials, ScrapeRun, ScrapeStatus, SearchSession,
};

/// Output returned by a single platform scraper execution.
#[derive(Debug, Clone)]
pub struct ScraperOutcome {
    pub platform: Platform,
    pub status: ScrapeStatus,
    pub offers: Vec<JobOffer>,
    pub error_message: Option<String>,
}

/// Port for querying and persisting `JobOffer` aggregates.
#[async_trait]
pub trait JobRepository: Send + Sync {
    async fn upsert_batch(&self, offers: &[JobOffer]) -> Result<u32, DomainError>;
    async fn search(&self, filter: &JobFilter) -> Result<JobSearchResponse, DomainError>;
    async fn get_by_id(&self, id: JobId) -> Result<Option<JobOffer>, DomainError>;
    async fn count_by_platform(&self) -> Result<Vec<(Platform, u64)>, DomainError>;
    async fn record_search_session(&self, session: &SearchSession) -> Result<(), DomainError>;
    async fn purge_expired(&self, now: DateTime<Utc>) -> Result<u32, DomainError>;
}

/// Port for persisting and querying `ScrapeRun` audit logs.
#[async_trait]
pub trait ScrapeRunRepository: Send + Sync {
    async fn record_run(&self, run: &ScrapeRun) -> Result<(), DomainError>;
    async fn list_recent(&self, limit: u32) -> Result<Vec<ScrapeRun>, DomainError>;
    async fn latest_per_platform(&self) -> Result<Vec<PlatformStatus>, DomainError>;
}

/// Port for scraping a specific French pure-player job platform.
#[async_trait]
pub trait JobScraper: Send + Sync {
    fn platform(&self) -> Platform;
    async fn scrape(&self, query: Option<&str>, location: Option<&str>) -> ScraperOutcome;
}

/// Port for encrypted write-only storage of external `OAuth2` / API provider credentials.
#[async_trait]
pub trait CredentialsRepository: Send + Sync {
    async fn upsert(
        &self,
        provider: &str,
        creds: &ProviderCredentials,
    ) -> Result<IntegrationStatus, DomainError>;
    async fn get_decrypted(&self, provider: &str) -> Result<Option<ProviderCredentials>, DomainError>;
    async fn list_statuses(&self) -> Result<Vec<IntegrationStatus>, DomainError>;
    async fn delete(&self, provider: &str) -> Result<(), DomainError>;
}
