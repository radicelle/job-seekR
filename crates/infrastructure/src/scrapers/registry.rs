use std::sync::Arc;

use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::ports::JobScraper;

use crate::scrapers::geo::FrenchGeoResolver;
use crate::scrapers::http_client::HttpScraperClient;
use crate::scrapers::platforms::{
    apec, cadremploi, france_travail, freework, hellowork, linkedin, meteojob, welcome_to_the_jungle,
};

/// Returns all 8 supported job platform scrapers configured with their live URLs.
pub fn default_scrapers() -> Vec<Arc<dyn JobScraper>> {
    let http = HttpScraperClient::new();
    let geo = FrenchGeoResolver::new(http.clone());
    vec![
        Arc::new(linkedin(Platform::LinkedIn.base_url(), http.clone())),
        Arc::new(welcome_to_the_jungle(
            Platform::WelcomeToTheJungle.base_url(),
            http.clone(),
        )),
        Arc::new(hellowork(Platform::HelloWork.base_url(), http.clone())),
        Arc::new(apec(Platform::Apec.base_url(), http.clone())),
        Arc::new(freework(Platform::FreeWork.base_url(), http.clone()).with_geo(geo.clone())),
        Arc::new(
            france_travail(Platform::FranceTravail.base_url(), http.clone()).with_geo(geo),
        ),
        Arc::new(cadremploi(Platform::Cadremploi.base_url(), http.clone())),
        Arc::new(meteojob(Platform::Meteojob.base_url(), http)),
    ]
}
