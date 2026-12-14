use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::facets::JobSearchResponse;
use jobseekr_domain::model::filter::JobFilter;
use jobseekr_domain::model::job::{JobId, JobOffer};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{PlatformStatus, ScrapeRun, SearchSession};
use jobseekr_domain::ports::{JobRepository, ScrapeRunRepository};
use jobseekr_domain::services::filtering::filter_and_rank_jobs;
use tokio::sync::RwLock;

/// Fast in-memory `JobRepository` backed by `RwLock<HashMap<String, JobOffer>>`.
#[derive(Debug, Default, Clone)]
pub struct InMemoryJobRepository {
    offers: Arc<RwLock<HashMap<String, JobOffer>>>,
    sessions: Arc<RwLock<Vec<SearchSession>>>,
}

impl InMemoryJobRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl JobRepository for InMemoryJobRepository {
    async fn upsert_batch(&self, offers: &[JobOffer]) -> Result<u32, DomainError> {
        let mut guard = self.offers.write().await;
        let mut count: u32 = 0;
        for offer in offers {
            let key = offer.dedup_key();
            guard.insert(key, offer.clone());
            count = count.saturating_add(1);
        }
        Ok(count)
    }

    async fn search(&self, filter: &JobFilter) -> Result<JobSearchResponse, DomainError> {
        let guard = self.offers.read().await;
        let all: Vec<JobOffer> = guard.values().cloned().collect();
        drop(guard);
        filter_and_rank_jobs(&all, filter, Utc::now())
    }

    async fn get_by_id(&self, id: JobId) -> Result<Option<JobOffer>, DomainError> {
        let guard = self.offers.read().await;
        Ok(guard.values().find(|o| o.id == id).cloned())
    }

    async fn count_by_platform(&self) -> Result<Vec<(Platform, u64)>, DomainError> {
        let guard = self.offers.read().await;
        let mut counts: HashMap<Platform, u64> = HashMap::new();
        for offer in guard.values() {
            *counts.entry(offer.platform).or_insert(0) += 1;
        }
        Ok(counts.into_iter().collect())
    }

    async fn record_search_session(&self, session: &SearchSession) -> Result<(), DomainError> {
        let mut guard = self.sessions.write().await;
        guard.push(session.clone());
        Ok(())
    }

    async fn purge_expired(&self, now: DateTime<Utc>) -> Result<u32, DomainError> {
        let mut offers_guard = self.offers.write().await;
        let before = offers_guard.len();
        offers_guard.retain(|_, o| o.expires_at.is_none_or(|exp| exp >= now));
        let purged = before.saturating_sub(offers_guard.len());
        drop(offers_guard);

        let mut sessions_guard = self.sessions.write().await;
        sessions_guard.retain(|s| s.expires_at >= now);
        Ok(u32::try_from(purged).unwrap_or(u32::MAX))
    }
}

/// Fast in-memory `ScrapeRunRepository`.
#[derive(Debug, Default, Clone)]
pub struct InMemoryScrapeRunRepository {
    runs: Arc<RwLock<Vec<ScrapeRun>>>,
}

impl InMemoryScrapeRunRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl ScrapeRunRepository for InMemoryScrapeRunRepository {
    async fn record_run(&self, run: &ScrapeRun) -> Result<(), DomainError> {
        let mut guard = self.runs.write().await;
        guard.push(run.clone());
        Ok(())
    }

    async fn list_recent(&self, limit: u32) -> Result<Vec<ScrapeRun>, DomainError> {
        let guard = self.runs.read().await;
        let mut sorted = guard.clone();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.started_at));
        sorted.truncate(limit as usize);
        Ok(sorted)
    }

    async fn latest_per_platform(&self) -> Result<Vec<PlatformStatus>, DomainError> {
        let guard = self.runs.read().await;
        let mut latest: HashMap<Platform, &ScrapeRun> = HashMap::new();
        for run in guard.iter() {
            match latest.get(&run.platform) {
                Some(prev) if prev.started_at >= run.started_at => {}
                _ => {
                    latest.insert(run.platform, run);
                }
            }
        }
        Ok(latest
            .into_iter()
            .map(|(platform, run)| {
                let info = platform.info();
                PlatformStatus {
                    platform,
                    display_name: info.display_name,
                    base_url: info.base_url,
                    focus_area: info.focus_area,
                    job_count: 0,
                    last_status: Some(run.status),
                    last_scraped_at: Some(run.finished_at),
                }
            })
            .collect())
    }
}
