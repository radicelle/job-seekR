use jobseekr_domain::model::job::{ContractType, ExperienceLevel, RemotePolicy};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::model::scrape::{ProviderCredentials, ScrapeStatus};
use jobseekr_domain::ports::JobScraper;
use jobseekr_infrastructure::scrapers::geo::FrenchGeoResolver;
use jobseekr_infrastructure::scrapers::http_client::HttpScraperClient;
use jobseekr_infrastructure::scrapers::platforms::{
    adzuna, apec, arbeitnow, cadremploi, france_travail, freework, hellowork, jobicy, linkedin,
    meteojob, remote_ok, remotive, welcome_to_the_jungle,
};
use wiremock::matchers::{method, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn json_ld_fixture(title: &str, company: &str, city: &str, contract: &str, remote: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="fr"><head>
<script type="application/ld+json">
{{
  "@context": "https://schema.org",
  "@type": "JobPosting",
  "title": "{title}",
  "description": "<p>Poste {title} avec Rust, PostgreSQL et React.</p>",
  "datePosted": "2026-12-10",
  "employmentType": "{contract}",
  "jobLocationType": "{remote}",
  "hiringOrganization": {{ "name": "{company}" }},
  "jobLocation": {{ "address": {{ "addressLocality": "{city}", "postalCode": "75009" }} }},
  "baseSalary": {{ "value": {{ "minValue": 65000, "maxValue": 85000, "unitText": "YEAR" }} }},
  "url": "/offres/123"
}}
</script>
</head><body></body></html>"#
    )
}

type ScraperFactory = Box<dyn FnOnce(String) -> Box<dyn JobScraper>>;

#[tokio::test]
async fn all_eight_platform_scrapers_extract_offers() {
    let http = HttpScraperClient::new();
    let cases: Vec<(Platform, ScraperFactory)> = vec![
        (
            Platform::LinkedIn,
            Box::new({
                let h = http.clone();
                move |u| Box::new(linkedin(u, h))
            }),
        ),
        (
            Platform::WelcomeToTheJungle,
            Box::new({
                let h = http.clone();
                move |u| Box::new(welcome_to_the_jungle(u, h))
            }),
        ),
        (
            Platform::HelloWork,
            Box::new({
                let h = http.clone();
                move |u| Box::new(hellowork(u, h))
            }),
        ),
        (
            Platform::Apec,
            Box::new({
                let h = http.clone();
                move |u| Box::new(apec(u, h))
            }),
        ),
        (
            Platform::FreeWork,
            Box::new({
                let h = http.clone();
                move |u| Box::new(freework(u, h))
            }),
        ),
        (
            Platform::FranceTravail,
            Box::new({
                let h = http.clone();
                move |u| Box::new(france_travail(u, h))
            }),
        ),
        (
            Platform::Cadremploi,
            Box::new({
                let h = http.clone();
                move |u| Box::new(cadremploi(u, h))
            }),
        ),
        (
            Platform::Meteojob,
            Box::new({
                let h = http.clone();
                move |u| Box::new(meteojob(u, h))
            }),
        ),
    ];

    for (platform, factory) in cases {
        let server = MockServer::start().await;
        let html = json_ld_fixture(
            "Senior Rust Engineer",
            "FrenchTech",
            "Paris",
            "CDI",
            "TELECOMMUTE",
        );

        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string(html))
            .mount(&server)
            .await;

        let scraper = factory(server.uri());
        let outcome = scraper.scrape(Some("Rust"), Some("Paris")).await;

        assert_eq!(outcome.platform, platform);
        assert_eq!(outcome.status, ScrapeStatus::Success);
        assert_eq!(outcome.offers.len(), 1);
        assert_eq!(outcome.offers[0].contract_type, ContractType::Cdi);
        assert_eq!(outcome.offers[0].remote_policy, RemotePolicy::FullRemote);
        assert_eq!(outcome.offers[0].location.city, "Paris");
        assert!(outcome.offers[0].skills.contains(&"Rust".to_string()));
    }
}

#[tokio::test]
async fn scraper_reports_rate_limited_and_blocked_without_panicking() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;

    let scraper = welcome_to_the_jungle(server.uri(), HttpScraperClient::new());
    let outcome = scraper.scrape(Some("Rust"), None).await;
    assert_eq!(outcome.status, ScrapeStatus::RateLimited);
    assert_eq!(outcome.offers.len(), 0);

    let blocked_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&blocked_server)
        .await;

    let scraper2 = apec(blocked_server.uri(), HttpScraperClient::new());
    let outcome2 = scraper2.scrape(Some("Rust"), None).await;
    assert_eq!(outcome2.status, ScrapeStatus::Blocked);
    assert_eq!(outcome2.offers.len(), 0);
}

#[tokio::test]
async fn linkedin_guest_html_extracts_clean_offers() {
    let server = MockServer::start().await;
    let html = r#"<!DOCTYPE html><ul><li>
      <div class="base-card base-search-card" data-entity-urn="urn:li:jobPosting:4367209310">
        <a class="base-card__full-link" href="https://fr.linkedin.com/jobs/view/developpeur-rust-4367209310?trackingId=abc123">
          <span class="sr-only">Développeur Rust Senior</span>
        </a>
        <div class="search-entity-media">
          <img data-delayed-url="https://media.licdn.com/logo.png" alt="Devoteam">
        </div>
        <div class="base-search-card__info">
          <h3 class="base-search-card__title">
            Développeur   Rust   Senior
          </h3>
          <h4 class="base-search-card__subtitle">
            Devoteam France
          </h4>
          <span class="job-search-card__location">Paris, Île-de-France</span>
          <time datetime="2026-12-10">Il y a 2 jours</time>
        </div>
      </div>
    </li></ul>"#;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(html))
        .mount(&server)
        .await;

    let scraper = linkedin(server.uri(), HttpScraperClient::new());
    let outcome = scraper.scrape(Some("Rust"), Some("Paris")).await;

    assert_eq!(outcome.platform, Platform::LinkedIn);
    assert_eq!(outcome.status, ScrapeStatus::Success);
    assert_eq!(outcome.offers.len(), 1);
    let offer = &outcome.offers[0];
    assert_eq!(offer.external_id, "4367209310");
    assert_eq!(offer.title, "Développeur Rust Senior");
    assert_eq!(offer.company.name, "Devoteam France");
    assert_eq!(offer.location.city, "Paris, Île-de-France");
    assert_eq!(
        offer.url,
        "https://fr.linkedin.com/jobs/view/developpeur-rust-4367209310"
    );
    assert!(offer.skills.contains(&"Rust".to_string()));
}

#[tokio::test]
async fn freework_json_api_extracts_structured_offers() {
    let server = MockServer::start().await;
    let json = r#"[{
      "id": 705489,
      "title": "Architecte Rust & PostgreSQL H/F",
      "slug": "architecte-rust-postgresql",
      "description": "<p>Mission Backend Rust avec Docker et Kubernetes.</p>",
      "experienceLevel": "senior",
      "minAnnualSalary": 65000,
      "maxAnnualSalary": 75000,
      "remoteMode": "partial",
      "contracts": ["contractor"],
      "location": {
        "locality": "Lyon",
        "postalCode": "69001",
        "adminLevel1": "Auvergne-Rhône-Alpes"
      },
      "company": {
        "name": "VIVERIS",
        "logo": { "small": "https://api.free-work.com/logo.png" }
      },
      "skills": [{ "name": "Rust" }, { "name": "PostgreSQL" }],
      "publishedAt": "2026-12-14T16:00:06+01:00"
    }]"#;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(json))
        .mount(&server)
        .await;

    let scraper = freework(server.uri(), HttpScraperClient::new());
    let outcome = scraper.scrape(Some("Rust"), None).await;

    assert_eq!(outcome.platform, Platform::FreeWork);
    assert_eq!(outcome.status, ScrapeStatus::Success);
    assert_eq!(outcome.offers.len(), 1);
    let offer = &outcome.offers[0];
    assert_eq!(offer.external_id, "705489");
    assert_eq!(offer.title, "Architecte Rust & PostgreSQL H/F");
    assert_eq!(offer.company.name, "VIVERIS");
    assert_eq!(offer.location.city, "Lyon");
    assert_eq!(offer.location.department.as_deref(), Some("69"));
    assert_eq!(offer.contract_type, ContractType::Freelance);
    assert_eq!(offer.remote_policy, RemotePolicy::Hybrid);
    assert_eq!(offer.experience_level, ExperienceLevel::Senior);
    assert_eq!(offer.salary.as_ref().and_then(|s| s.min_eur), Some(65_000));
    assert_eq!(offer.salary.as_ref().and_then(|s| s.max_eur), Some(75_000));
    assert!(offer.url.ends_with("/fr/tech-it/jobs/architecte-rust-postgresql"));
    assert!(offer.skills.contains(&"Docker".to_string()));
}

#[tokio::test]
async fn hellowork_and_meteojob_cards_extract_real_company_and_url() {
    let hw_server = MockServer::start().await;
    let hw_html = r#"<!DOCTYPE html><ul>
      <li data-id-storage-item-id="83247207">
        <input type="hidden" name="offerId" value="83247207">
        <input type="hidden" name="title" value="Développeur Flutter H/F">
        <input type="hidden" name="company" value="Alpee">
        <a href="/fr-fr/emplois/83247207.html">Voir</a>
        <span data-cy="localisationCard">Chambéry - 73</span>
        <span>CDI Télétravail partiel</span>
      </li>
    </ul>"#;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(hw_html))
        .mount(&hw_server)
        .await;

    let hw_out = hellowork(hw_server.uri(), HttpScraperClient::new())
        .scrape(Some("Flutter"), None)
        .await;
    assert_eq!(hw_out.offers.len(), 1);
    assert_eq!(hw_out.offers[0].external_id, "83247207");
    assert_eq!(hw_out.offers[0].title, "Développeur Flutter H/F");
    assert_eq!(hw_out.offers[0].company.name, "Alpee");
    assert_eq!(hw_out.offers[0].location.city, "Chambéry - 73");
    assert_eq!(hw_out.offers[0].location.department.as_deref(), Some("73"));
    assert_eq!(hw_out.offers[0].contract_type, ContractType::Cdi);
    assert!(hw_out.offers[0].url.ends_with("/fr-fr/emplois/83247207.html"));

    let mj_server = MockServer::start().await;
    let mj_html = r#"<!DOCTYPE html><ul>
      <li id="job-offer-58535395">
        <article class="cc-job-offer-list-item__card">
          <cc-job-offer-logo><img alt="PHI RH" src="/images/logo.png"></cc-job-offer-logo>
          <div>
            <h2><a class="cc-job-offer-list-item__link" href="/jobs/58535395">Développeur JAVA</a></h2>
            <p>PHI RH</p>
            <span class="cc-badge">Nouveau</span>
            <span class="cc-badge">Brest (29)</span>
          </div>
        </article>
      </li>
    </ul>"#;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(mj_html))
        .mount(&mj_server)
        .await;

    let mj_out = meteojob(mj_server.uri(), HttpScraperClient::new())
        .scrape(Some("Java"), None)
        .await;
    assert_eq!(mj_out.offers.len(), 1);
    assert_eq!(mj_out.offers[0].external_id, "58535395");
    assert_eq!(mj_out.offers[0].title, "Développeur JAVA");
    assert_eq!(mj_out.offers[0].company.name, "PHI RH");
    assert_eq!(mj_out.offers[0].location.city, "Brest (29)");
    assert_eq!(mj_out.offers[0].location.department.as_deref(), Some("29"));
    assert!(mj_out.offers[0].url.ends_with("/jobs/58535395"));

    let ft_server = MockServer::start().await;
    let ft_html = r#"<!DOCTYPE html><ul>
      <li class="result">
        <a href="/offres/recherche/detail/217PFYQ"><h2>Développeur Java Keycloak (H/F)</h2></a>
        <p class="company">SERA - 69 - Lyon 3e Arrondissement</p>
      </li>
    </ul>"#;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ft_html))
        .mount(&ft_server)
        .await;

    let ft_out = france_travail(ft_server.uri(), HttpScraperClient::new())
        .scrape(Some("Java"), None)
        .await;
    assert_eq!(ft_out.offers.len(), 1);
    assert_eq!(ft_out.offers[0].company.name, "SERA");
    assert_eq!(ft_out.offers[0].location.department.as_deref(), Some("69"));
    assert_eq!(ft_out.offers[0].location.city, "Lyon 3e Arrondissement");
}

#[tokio::test]
async fn france_travail_and_freework_resolve_french_commune_via_geo_api() {
    let geo_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"[{"code":"14118","nom":"Caen","departement":{"code":"14","nom":"Calvados"},"region":{"code":"28","nom":"Normandie"}}]"#,
        ))
        .mount(&geo_server)
        .await;

    let http = HttpScraperClient::new();
    let geo = FrenchGeoResolver::with_base_url(geo_server.uri(), http.clone());

    let ft_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("lieux", "14118"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"<!DOCTYPE html><ul><li class="result"><a href="/offres/1"><h2>Dev Rust</h2></a><p class="company">ACME - 14 - Caen</p></li></ul>"#,
        ))
        .mount(&ft_server)
        .await;

    let ft_out = france_travail(ft_server.uri(), http.clone())
        .with_geo(geo.clone())
        .scrape(Some("Rust"), Some("Caen"))
        .await;
    assert_eq!(ft_out.offers.len(), 1);
    assert_eq!(ft_out.offers[0].location.city, "Caen");
    assert_eq!(ft_out.offers[0].location.department.as_deref(), Some("14"));

    let freework_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("locationKeys", "fr~normandie~calvados~caen"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"[{"id":99,"title":"Dev Rust Caen","slug":"dev-rust-caen","location":{"locality":"Caen","postalCode":"14000"},"company":{"name":"NormandyTech"}}]"#,
        ))
        .mount(&freework_server)
        .await;

    let freework_out = freework(freework_server.uri(), http)
        .with_geo(geo)
        .scrape(Some("Rust"), Some("Caen"))
        .await;
    assert_eq!(freework_out.offers.len(), 1);
    assert_eq!(freework_out.offers[0].location.city, "Caen");
}

#[tokio::test]
async fn remotive_arbeitnow_jobicy_and_adzuna_json_apis_extract_offers() {
    let http = HttpScraperClient::new();

    let rem_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"jobs":[{"id":1,"title":"Senior Rust Engineer","company_name":"RemoteCo","candidate_required_location":"Europe","job_type":"full_time","description":"<p>Rust & PostgreSQL</p>","tags":["Rust"],"url":"https://remotive.com/jobs/1","publication_date":"2026-12-12T10:00:00"}]}"#,
        ))
        .mount(&rem_server)
        .await;
    let rem_out = remotive(rem_server.uri(), http.clone())
        .scrape(Some("Rust"), None)
        .await;
    assert_eq!(rem_out.offers.len(), 1);
    assert_eq!(rem_out.offers[0].platform, Platform::Remotive);
    assert_eq!(rem_out.offers[0].remote_policy, RemotePolicy::FullRemote);

    let arb_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"data":[{"slug":"rust-dev-1","title":"Rust Backend Developer","company_name":"EuroTech","description":"Axum + Docker","remote":true,"url":"https://www.arbeitnow.com/jobs/1","tags":["Rust"],"job_types":["full time"],"location":"Remote","created_at":1797263726}]}"#,
        ))
        .mount(&arb_server)
        .await;
    let arb_out = arbeitnow(arb_server.uri(), http.clone())
        .scrape(Some("Rust"), None)
        .await;
    assert_eq!(arb_out.offers.len(), 1);
    assert_eq!(arb_out.offers[0].platform, Platform::Arbeitnow);

    let jobicy_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"jobs":[{"id":2,"jobTitle":"AI Software Engineer","companyName":"Supabase","jobGeo":"France","jobType":["Full-Time"],"jobLevel":"Senior","jobExcerpt":"Rust & Python","url":"https://jobicy.com/jobs/2","pubDate":"2026-12-14T08:00:00+00:00","annualSalaryMin":70000,"annualSalaryMax":95000}]}"#,
        ))
        .mount(&jobicy_server)
        .await;
    let jobicy_out = jobicy(jobicy_server.uri(), http.clone())
        .scrape(Some("Rust"), None)
        .await;
    assert_eq!(jobicy_out.offers.len(), 1);
    assert_eq!(jobicy_out.offers[0].platform, Platform::Jobicy);

    let adzuna_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"results":[{"id":"az-1","title":"Développeur Rust","description":"Backend Rust","company":{"display_name":"FrenchCo"},"location":{"display_name":"Caen (14)"},"contract_type":"permanent","salary_min":50000,"salary_max":65000,"redirect_url":"https://www.adzuna.fr/details/1","created":"2026-12-14T10:00:00Z"}]}"#,
        ))
        .mount(&adzuna_server)
        .await;
    let adzuna_out = adzuna(
        adzuna_server.uri(),
        http,
        None,
        Some(ProviderCredentials {
            client_id: "test_id".to_string(),
            client_secret: "test_key".to_string(),
        }),
    )
    .scrape(Some("Rust"), Some("Caen"))
    .await;
    assert_eq!(adzuna_out.offers.len(), 1);
    assert_eq!(adzuna_out.offers[0].platform, Platform::Adzuna);
    assert_eq!(adzuna_out.offers[0].location.department.as_deref(), Some("14"));

    let rok_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"[{"legal":"RemoteOK API"},{"id":"1138907","position":"Staff Backend Engineer","company":"GitLab","location":"Worldwide","tags":["rust","backend"],"salary_min":120000,"salary_max":160000,"url":"https://remoteok.com/remote-jobs/1138907","date":"2026-12-13T01:40:16+00:00"}]"#,
        ))
        .mount(&rok_server)
        .await;
    let rok_out = remote_ok(rok_server.uri(), HttpScraperClient::new())
        .scrape(Some("Rust"), None)
        .await;
    assert_eq!(rok_out.offers.len(), 1);
    assert_eq!(rok_out.offers[0].platform, Platform::RemoteOk);
    assert_eq!(rok_out.offers[0].remote_policy, RemotePolicy::FullRemote);
    assert_eq!(rok_out.offers[0].salary.as_ref().and_then(|s| s.min_eur), Some(120_000));

    let li_remote_url = linkedin("https://www.linkedin.com", HttpScraperClient::new())
        .build_search_url(Some("Rust"), Some("remote"));
    assert!(li_remote_url.contains("f_WT=2"));
}
