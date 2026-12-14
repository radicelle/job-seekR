use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jobseekr_domain::model::platform::Platform;
use jobseekr_infrastructure::scrapers::json_ld::extract_jobs_from_html;

const SAMPLE_HTML: &str = r#"
<!DOCTYPE html>
<html lang="fr">
<head>
<script type="application/ld+json">
[
  {
    "@type": "JobPosting",
    "title": "Staff Rust Engineer",
    "description": "<p>Développement Rust, Axum, PostgreSQL, Docker, Kubernetes en France.</p>",
    "datePosted": "2026-12-10",
    "employmentType": "FULL_TIME",
    "hiringOrganization": { "name": "Qonto" },
    "jobLocation": { "address": { "addressLocality": "Paris", "postalCode": "75009" } },
    "baseSalary": { "value": { "minValue": 75000, "maxValue": 95000, "unitText": "YEAR" } },
    "url": "/fr/jobs/qonto-rust"
  },
  {
    "@type": "JobPosting",
    "title": "Architecte WebAssembly TypeScript",
    "description": "<p>React, TypeScript, Rust, WebAssembly, Playwright.</p>",
    "datePosted": "2026-12-11",
    "employmentType": "CONTRACTOR",
    "jobLocationType": "TELECOMMUTE",
    "hiringOrganization": { "name": "Ledger" },
    "jobLocation": { "address": { "addressLocality": "Paris", "postalCode": "75002" } },
    "baseSalary": { "value": { "minValue": 90000, "maxValue": 115000, "unitText": "YEAR" } },
    "url": "/fr/jobs/ledger-wasm"
  }
]
</script>
</head>
<body></body>
</html>
"#;

fn bench_scraper(c: &mut Criterion) {
    c.bench_function("extract_json_ld_jobs", |b| {
        b.iter(|| {
            extract_jobs_from_html(
                black_box(SAMPLE_HTML),
                Platform::WelcomeToTheJungle,
                "https://www.welcometothejungle.com",
                "article",
            )
        });
    });
}

criterion_group!(benches, bench_scraper);
criterion_main!(benches);
