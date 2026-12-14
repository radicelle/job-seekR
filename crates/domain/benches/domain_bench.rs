use chrono::Utc;
use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jobseekr_domain::model::filter::{JobFilter, SortBy};
use jobseekr_domain::model::job::{
    Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy, SalaryRange,
};
use jobseekr_domain::model::platform::Platform;
use jobseekr_domain::services::dedup::deduplicate_offers;
use jobseekr_domain::services::facets::compute_facets;
use jobseekr_domain::services::filtering::filter_and_rank_jobs;

fn generate_offers(count: usize) -> Vec<JobOffer> {
    let now = Utc::now();
    (0..count).map(|i| build_bench_offer(i, now)).collect()
}

fn build_bench_offer(i: usize, now: chrono::DateTime<Utc>) -> JobOffer {
    let platforms = Platform::all();
    let contracts = ContractType::all();
    let remotes = RemotePolicy::all();
    let levels = ExperienceLevel::all();
    let cities = ["Paris", "Lyon", "Nantes", "Toulouse", "Bordeaux", "Lille"];
    let titles = [
        "Senior Rust Backend Engineer",
        "Fullstack TypeScript React Lead",
        "Staff Platform Engineer Kubernetes",
    ];
    let min_sal = 45_000 + ((i as u32 % 10) * 5_000);
    JobOffer {
        id: JobId::new_random(),
        platform: platforms[i % platforms.len()],
        external_id: format!("ext-{i}"),
        title: format!("{} #{i}", titles[i % titles.len()]),
        company: Company {
            name: format!("FrenchTechCo {}", i % 120),
            logo_url: None,
            website: None,
            industry: Some("Software".to_string()),
        },
        description: "Développement systèmes distribués Rust, Axum, PostgreSQL, React, Docker."
            .to_string(),
        location: Location::france(cities[i % cities.len()]),
        contract_type: contracts[i % contracts.len()],
        remote_policy: remotes[i % remotes.len()],
        experience_level: levels[i % levels.len()],
        salary: SalaryRange::new(Some(min_sal), Some(min_sal + 15_000)).ok(),
        skills: vec!["Rust".to_string(), "PostgreSQL".to_string(), "React".to_string()],
        url: format!("https://example.fr/job/{i}"),
        published_at: now,
        scraped_at: now,
        search_id: None,
        search_criteria: None,
        expires_at: None,
    }
}

fn bench_domain(c: &mut Criterion) {
    let offers_10k = generate_offers(10_000);
    let offers_5k = generate_offers(5_000);
    let now = Utc::now();

    let filter = JobFilter {
        query: Some("Rust".to_string()),
        platforms: vec![Platform::WelcomeToTheJungle, Platform::FreeWork],
        min_salary_eur: Some(55_000),
        sort_by: SortBy::Relevance,
        page: 1,
        page_size: 24,
        ..Default::default()
    };

    c.bench_function("filter_and_rank_10k_offers", |b| {
        b.iter(|| filter_and_rank_jobs(black_box(&offers_10k), black_box(&filter), now));
    });

    c.bench_function("compute_facets_10k_offers", |b| {
        b.iter(|| compute_facets(black_box(offers_10k.iter())));
    });

    c.bench_function("deduplicate_5k_offers", |b| {
        b.iter(|| deduplicate_offers(black_box(offers_5k.clone())));
    });
}

criterion_group!(benches, bench_domain);
criterion_main!(benches);
