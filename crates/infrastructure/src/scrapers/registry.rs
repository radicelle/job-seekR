use std::sync::Arc;

use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::ports::{CredentialsRepository, JobScraper};

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::HttpScraperClient;
use crate::scrapers::platforms::{
    FranceTravailHybridScraper, adzuna, apec, arbeitnow, cadremploi, france_travail, freework,
    hellowork, jobicy, linkedin, meteojob, remote_ok, remotive, welcome_to_the_jungle,
};

/// Returns all 12 supported job platform scrapers without external credential repository.
pub fn default_scrapers() -> Vec<Arc<dyn JobScraper>> {
    default_scrapers_with_creds(None)
}

/// Returns all 12 supported job platform scrapers wired with the encrypted `CredentialsRepository`.
pub fn default_scrapers_with_creds(
    creds_repo: Option<Arc<dyn CredentialsRepository>>,
) -> Vec<Arc<dyn JobScraper>> {
    let http = HttpScraperClient::new();
    let geo = FrenchGeoResolver::new(http.clone());
    let ft_fallback = france_travail(Platform::FranceTravail.base_url(), http.clone())
        .with_geo(geo.clone());
    let ft_hybrid = FranceTravailHybridScraper::new(
        ft_fallback,
        http.clone(),
        Some(geo.clone()),
        creds_repo.clone(),
    );

    vec![
        Arc::new(linkedin(Platform::LinkedIn.base_url(), http.clone())),
        Arc::new(welcome_to_the_jungle(
            Platform::WelcomeToTheJungle.base_url(),
            http.clone(),
        )),
        Arc::new(hellowork(Platform::HelloWork.base_url(), http.clone())),
        Arc::new(apec(Platform::Apec.base_url(), http.clone())),
        Arc::new(freework(Platform::FreeWork.base_url(), http.clone()).with_geo(geo)),
        Arc::new(ft_hybrid),
        Arc::new(cadremploi(Platform::Cadremploi.base_url(), http.clone())),
        Arc::new(meteojob(Platform::Meteojob.base_url(), http.clone())),
        Arc::new(remotive(Platform::Remotive.base_url(), http.clone())),
        Arc::new(arbeitnow(Platform::Arbeitnow.base_url(), http.clone())),
        Arc::new(jobicy(Platform::Jobicy.base_url(), http.clone())),
        Arc::new(remote_ok(Platform::RemoteOk.base_url(), http.clone())),
        Arc::new(adzuna("https://api.adzuna.com", http, creds_repo, None)),
    ]
}
