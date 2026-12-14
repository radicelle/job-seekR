use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::facets::JobSearchResponse;
use jobseekr_domain::model::filter::{JobFilter, validate_filter};
use jobseekr_domain::model::job::{JobId, JobOffer};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{
    DEFAULT_JOB_TTL_DAYS, PlatformStatus, ScrapeRun, ScrapeStatus, ScrapeTriggerReport,
    SearchCriterion, SearchSession,
};
use jobseekr_domain::ports::{JobRepository, JobScraper, ScrapeRunRepository};
use jobseekr_domain::services::dedup::deduplicate_offers;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tracing::{info, warn};
use uuid::Uuid;

use crate::seed::demo_french_jobs;

/// Searches job offers using generic multi-facet filters.
#[derive(Clone)]
pub struct SearchJobsUseCase {
    repo: Arc<dyn JobRepository>,
}

impl SearchJobsUseCase {
    pub fn new(repo: Arc<dyn JobRepository>) -> Self {
        Self { repo }
    }

    #[tracing::instrument(skip(self))]
    pub async fn execute(&self, filter: &JobFilter) -> Result<JobSearchResponse, DomainError> {
        validate_filter(filter)?;
        let start = Instant::now();
        let mut response = self.repo.search(filter).await?;
        response.elapsed_ms = start.elapsed().as_millis() as u64;
        Ok(response)
    }
}

/// Retrieves a single job offer by ID.
#[derive(Clone)]
pub struct GetJobUseCase {
    repo: Arc<dyn JobRepository>,
}

impl GetJobUseCase {
    pub fn new(repo: Arc<dyn JobRepository>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, id: JobId) -> Result<JobOffer, DomainError> {
        self.repo
            .get_by_id(id)
            .await?
            .ok_or_else(|| DomainError::JobNotFound { id: id.to_string() })
    }
}

/// Scrapes selected or all French pure-player job platforms concurrently (bounded),
/// deduplicates results, persists them, and records per-platform `ScrapeRun` audits.
#[derive(Clone)]
pub struct ScrapePlatformsUseCase {
    job_repo: Arc<dyn JobRepository>,
    run_repo: Arc<dyn ScrapeRunRepository>,
    scrapers: Vec<Arc<dyn JobScraper>>,
    per_platform_timeout: Duration,
}

impl ScrapePlatformsUseCase {
    pub fn new(
        job_repo: Arc<dyn JobRepository>,
        run_repo: Arc<dyn ScrapeRunRepository>,
        scrapers: Vec<Arc<dyn JobScraper>>,
    ) -> Self {
        Self {
            job_repo,
            run_repo,
            scrapers,
            per_platform_timeout: Duration::from_secs(15),
        }
    }

    #[tracing::instrument(skip(self))]
    pub async fn execute(
        &self,
        platforms: Option<Vec<Platform>>,
        query: Option<String>,
        location: Option<String>,
    ) -> Result<ScrapeTriggerReport, DomainError> {
        let criterion = SearchCriterion {
            platforms: platforms.unwrap_or_default(),
            query,
            location,
        };
        self.execute_batch(vec![criterion], None).await
    }

    /// Executes a batch of search criteria in parallel across matching platforms,
    /// attaches a shared `search_id`, `search_criteria`, and TTL (default 14 days),
    /// purges expired rows, and stores all scraped results.
    #[tracing::instrument(skip(self))]
    pub async fn execute_batch(
        &self,
        criteria: Vec<SearchCriterion>,
        ttl_days: Option<u32>,
    ) -> Result<ScrapeTriggerReport, DomainError> {
        let now = Utc::now();
        let ttl = i64::from(ttl_days.unwrap_or(DEFAULT_JOB_TTL_DAYS as u32).clamp(1, 90));
        let expires_at = now + chrono::Duration::days(ttl);
        let search_id = Uuid::new_v4();
        let effective_criteria = if criteria.is_empty() {
            vec![SearchCriterion::default()]
        } else {
            criteria
        };

        let purged_expired = self.job_repo.purge_expired(now).await?;
        let session = SearchSession {
            id: search_id,
            criteria: effective_criteria.clone(),
            created_at: now,
            expires_at,
        };
        self.job_repo.record_search_session(&session).await?;

        let outcomes = self
            .spawn_and_collect_scrapes(&effective_criteria, search_id, expires_at)
            .await;
        let (runs, total_found, total_upserted) =
            self.persist_outcomes(outcomes).await?;

        info!(%search_id, purged_expired, total_found, total_upserted, "scrape cycle finished");
        Ok(ScrapeTriggerReport {
            search_id: Some(search_id),
            expires_at: Some(expires_at),
            purged_expired,
            total_found,
            total_upserted,
            runs,
        })
    }

    fn resolve_target_scrapers(&self, platforms: &[Platform]) -> Vec<Arc<dyn JobScraper>> {
        if platforms.is_empty() {
            self.scrapers.clone()
        } else {
            self.scrapers
                .iter()
                .filter(|s| platforms.contains(&s.platform()))
                .cloned()
                .collect()
        }
    }

    async fn spawn_and_collect_scrapes(
        &self,
        criteria: &[SearchCriterion],
        search_id: Uuid,
        expires_at: chrono::DateTime<Utc>,
    ) -> Vec<(ScrapeRun, Vec<jobseekr_domain::model::job::JobOffer>)> {
        let semaphore = Arc::new(Semaphore::new(4));
        let platform_locks: HashMap<Platform, Arc<Semaphore>> = Platform::all()
            .iter()
            .map(|p| (*p, Arc::new(Semaphore::new(1))))
            .collect();
        let multi_criteria = criteria.len() > 1;
        let mut join_set = JoinSet::new();

        for criterion in criteria {
            for scraper in self.resolve_target_scrapers(&criterion.platforms) {
                let permit = Arc::clone(&semaphore);
                let lock = platform_locks
                    .get(&scraper.platform())
                    .cloned()
                    .unwrap_or_else(|| Arc::new(Semaphore::new(1)));
                let crit = criterion.clone();
                let timeout_dur = self.per_platform_timeout;
                join_set.spawn(async move {
                    run_single_platform_scrape(
                        scraper, lock, permit, crit, timeout_dur, multi_criteria, search_id,
                        expires_at,
                    )
                    .await
                });
            }
        }

        let mut outcomes = Vec::new();
        while let Some(joined) = join_set.join_next().await {
            if let Ok(item) = joined {
                outcomes.push(item);
            }
        }
        outcomes
    }

    async fn persist_outcomes(
        &self,
        outcomes: Vec<(ScrapeRun, Vec<jobseekr_domain::model::job::JobOffer>)>,
    ) -> Result<(Vec<ScrapeRun>, u32, u32), DomainError> {
        let mut all_offers = Vec::new();
        let mut runs = Vec::with_capacity(outcomes.len());
        let mut total_found: u32 = 0;
        for (run, offers) in outcomes {
            total_found = total_found.saturating_add(run.jobs_found);
            all_offers.extend(offers);
            runs.push(run);
        }

        let deduped = deduplicate_offers(all_offers);
        let total_upserted = if deduped.is_empty() {
            0
        } else {
            self.job_repo.upsert_batch(&deduped).await?
        };

        for run in &mut runs {
            if run.status == ScrapeStatus::Success && run.jobs_found > 0 {
                run.jobs_upserted = run.jobs_found.min(total_upserted);
            }
            self.run_repo.record_run(run).await?;
        }
        Ok((runs, total_found, total_upserted))
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_single_platform_scrape(
    scraper: Arc<dyn JobScraper>,
    platform_lock: Arc<Semaphore>,
    permit: Arc<Semaphore>,
    crit: SearchCriterion,
    timeout_dur: Duration,
    multi_criteria: bool,
    search_id: Uuid,
    expires_at: chrono::DateTime<Utc>,
) -> (ScrapeRun, Vec<jobseekr_domain::model::job::JobOffer>) {
    let _platform_guard = platform_lock.acquire_owned().await;
    let _acquired = permit.acquire_owned().await;
    let platform = scraper.platform();
    let started_at = Utc::now();
    let timer = Instant::now();

    let mut outcome = match tokio::time::timeout(
        timeout_dur,
        scraper.scrape(crit.query.as_deref(), crit.location.as_deref()),
    )
    .await
    {
        Ok(res) => res,
        Err(_) => {
            warn!(%platform, "platform scrape timed out");
            jobseekr_domain::ports::ScraperOutcome {
                platform,
                status: ScrapeStatus::Failed,
                offers: Vec::new(),
                error_message: Some("scrape timed out".to_string()),
            }
        }
    };

    if multi_criteria {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    for offer in &mut outcome.offers {
        offer.search_id = Some(search_id);
        offer.search_criteria = Some(crit.clone());
        offer.expires_at = Some(expires_at);
    }

    let run = ScrapeRun {
        id: Uuid::new_v4(),
        search_id: Some(search_id),
        platform,
        status: outcome.status,
        jobs_found: outcome.offers.len() as u32,
        jobs_upserted: 0,
        duration_ms: timer.elapsed().as_millis() as u64,
        error_message: outcome.error_message,
        started_at,
        finished_at: Utc::now(),
    };
    (run, outcome.offers)
}

/// Lists all supported French platforms with live job counts and latest scrape status.
#[derive(Clone)]
pub struct ListPlatformsUseCase {
    job_repo: Arc<dyn JobRepository>,
    run_repo: Arc<dyn ScrapeRunRepository>,
}

impl ListPlatformsUseCase {
    pub fn new(job_repo: Arc<dyn JobRepository>, run_repo: Arc<dyn ScrapeRunRepository>) -> Self {
        Self { job_repo, run_repo }
    }

    pub async fn execute(&self) -> Result<Vec<PlatformStatus>, DomainError> {
        let counts = self.job_repo.count_by_platform().await?;
        let latest = self.run_repo.latest_per_platform().await?;

        let statuses = Platform::all()
            .iter()
            .map(|&platform| {
                let info = platform.info();
                let job_count = counts
                    .iter()
                    .find(|(p, _)| *p == platform)
                    .map_or(0, |(_, c)| *c);
                let run_info = latest.iter().find(|s| s.platform == platform);

                PlatformStatus {
                    platform,
                    display_name: info.display_name,
                    base_url: info.base_url,
                    focus_area: info.focus_area,
                    job_count,
                    last_status: run_info.and_then(|r| r.last_status),
                    last_scraped_at: run_info.and_then(|r| r.last_scraped_at),
                }
            })
            .collect();

        Ok(statuses)
    }
}

/// Lists recent scrape audit runs.
#[derive(Clone)]
pub struct GetScrapeHistoryUseCase {
    run_repo: Arc<dyn ScrapeRunRepository>,
}

impl GetScrapeHistoryUseCase {
    pub fn new(run_repo: Arc<dyn ScrapeRunRepository>) -> Self {
        Self { run_repo }
    }

    pub async fn execute(&self, limit: u32) -> Result<Vec<ScrapeRun>, DomainError> {
        self.run_repo.list_recent(limit.clamp(1, 100)).await
    }
}

/// Seeds realistic French job offers for local exploration when desired.
#[derive(Clone)]
pub struct SeedDemoJobsUseCase {
    job_repo: Arc<dyn JobRepository>,
}

impl SeedDemoJobsUseCase {
    pub fn new(job_repo: Arc<dyn JobRepository>) -> Self {
        Self { job_repo }
    }

    pub async fn execute(&self) -> Result<u32, DomainError> {
        let jobs = demo_french_jobs();
        self.job_repo.upsert_batch(&jobs).await
    }
}
