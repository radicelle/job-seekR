pub mod errors;
pub mod model;
#[cfg(not(target_arch = "wasm32"))]
pub mod ports;
pub mod services;

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use crate::errors::DomainError;
    use crate::model::filter::{JobFilter, SortBy, validate_filter};
    use crate::model::job::{
        Company, ContractType, ExperienceLevel, JobId, JobOffer, Location, RemotePolicy,
        SalaryRange,
    };
    use crate::model::platform::Platform;
    use crate::services::dedup::deduplicate_offers;
    use crate::services::filtering::filter_and_rank_jobs;

    fn sample_offer(
        platform: Platform,
        title: &str,
        company: &str,
        city: &str,
        salary_min: Option<u32>,
        salary_max: Option<u32>,
        skills: &[&str],
    ) -> JobOffer {
        let mut offer = JobOffer {
            id: JobId::new_random(),
            platform,
            external_id: format!("{platform}-{title}"),
            title: title.to_string(),
            company: Company {
                name: company.to_string(),
                logo_url: None,
                website: None,
                industry: Some("Tech".to_string()),
            },
            description: format!("Poste de {title} chez {company} à {city}."),
            location: Location::france(city),
            contract_type: ContractType::Cdi,
            remote_policy: RemotePolicy::Hybrid,
            experience_level: ExperienceLevel::Senior,
            salary: SalaryRange::new(salary_min, salary_max).ok(),
            skills: skills.iter().map(|s| (*s).to_string()).collect(),
            url: format!("https://example.fr/jobs/{title}"),
            published_at: Utc::now(),
            scraped_at: Utc::now(),
        };
        offer.id = JobId::from_dedup_key(&offer.dedup_key());
        offer
    }

    #[test]
    fn salary_range_rejects_inverted_bounds() {
        let err = SalaryRange::new(Some(80_000), Some(60_000)).expect_err("inverted salary range");
        assert_eq!(
            err,
            DomainError::InvalidSalaryRange {
                min: 80_000,
                max: 60_000
            }
        );
    }

    #[test]
    fn filter_validation_rejects_zero_page_and_oversized_page_size() {
        let mut filter = JobFilter {
            page: 0,
            ..Default::default()
        };
        assert!(validate_filter(&filter).is_err());

        filter.page = 1;
        filter.page_size = 250;
        assert!(validate_filter(&filter).is_err());
    }

    #[test]
    fn filter_and_rank_filters_by_platform_salary_and_skills() {
        let jobs = vec![
            sample_offer(
                Platform::WelcomeToTheJungle,
                "Staff Rust Engineer",
                "Qonto",
                "Paris",
                Some(75_000),
                Some(95_000),
                &["Rust", "PostgreSQL", "Axum"],
            ),
            sample_offer(
                Platform::HelloWork,
                "Développeur Java",
                "Capgemini",
                "Lyon",
                Some(45_000),
                Some(55_000),
                &["Java", "Spring"],
            ),
            sample_offer(
                Platform::FreeWork,
                "Lead Rust Backend",
                "Alan",
                "Paris",
                Some(85_000),
                Some(105_000),
                &["Rust", "Tokio", "Kubernetes"],
            ),
        ];

        let filter = JobFilter {
            query: Some("Rust".to_string()),
            min_salary_eur: Some(70_000),
            location: Some("Paris".to_string()),
            sort_by: SortBy::SalaryDesc,
            ..Default::default()
        };

        let res = filter_and_rank_jobs(&jobs, &filter, Utc::now()).expect("valid filter");
        assert_eq!(res.total, 2);
        assert_eq!(res.items[0].company.name, "Alan");
        assert_eq!(res.items[1].company.name, "Qonto");
        assert_eq!(res.facets.platforms.len(), 2);
    }

    #[test]
    fn deduplicate_merges_skills_and_retains_salary() {
        let mut a = sample_offer(
            Platform::WelcomeToTheJungle,
            "Senior Rust Engineer",
            "Doctolib",
            "Paris",
            None,
            None,
            &["Rust"],
        );
        a.description = "Short".to_string();

        let mut b = sample_offer(
            Platform::Apec,
            "Senior Rust Engineer",
            "Doctolib",
            "Paris",
            Some(70_000),
            Some(85_000),
            &["PostgreSQL", "Docker"],
        );
        b.description = "Much longer description with full details.".to_string();

        let deduped = deduplicate_offers(vec![a, b]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(
            deduped[0].salary.and_then(|s| s.min_eur),
            Some(70_000)
        );
        assert_eq!(deduped[0].skills.len(), 3);
    }
}
