pub mod seed;
pub mod use_cases;

pub use seed::demo_french_jobs;
pub use use_cases::{
    GetJobUseCase, GetScrapeHistoryUseCase, ListPlatformsUseCase, ScrapePlatformsUseCase,
    SearchJobsUseCase, SeedDemoJobsUseCase,
};
