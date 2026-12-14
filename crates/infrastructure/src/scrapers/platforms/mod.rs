mod freework;
mod french_html;
mod linkedin;
mod oauth;
mod official_apis;
mod remote_apis;

pub use freework::{FreeWorkApiScraper, freework};
pub use french_html::{
    FrenchPlatformScraper, PlatformScraperConfig, apec, cadremploi, france_travail, hellowork,
    meteojob, welcome_to_the_jungle,
};
pub use linkedin::{LinkedInScraper, linkedin};
pub use oauth::{
    verify_adzuna_credentials, verify_france_travail_oauth, verify_linkedin_oauth,
};
pub use official_apis::{AdzunaApiScraper, FranceTravailHybridScraper, adzuna};
pub use remote_apis::{
    ArbeitnowApiScraper, JobicyApiScraper, RemoteOkApiScraper, RemotiveApiScraper, arbeitnow,
    jobicy, remote_ok, remotive,
};
