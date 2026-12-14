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
            search_id: None,
            search_criteria: None,
            expires_at: None,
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

    #[test]
    fn location_filter_supports_multi_city_and_french_zones() {
        let paris = sample_offer(
            Platform::LinkedIn,
            "Rust Dev",
            "A",
            "Paris",
            None,
            None,
            &[],
        );
        let mut boulogne = sample_offer(
            Platform::FreeWork,
            "Rust Dev",
            "B",
            "Boulogne-Billancourt",
            None,
            None,
            &[],
        );
        boulogne.location.department = Some("92".to_string());
        let mut nantes = sample_offer(
            Platform::HelloWork,
            "Rust Dev",
            "C",
            "Nantes",
            None,
            None,
            &[],
        );
        nantes.location.department = Some("44".to_string());
        let mut brest = sample_offer(
            Platform::Meteojob,
            "Java Dev",
            "D",
            "Brest (29)",
            None,
            None,
            &[],
        );
        brest.location.department = Some("29".to_string());

        let jobs = vec![paris, boulogne, nantes, brest];

        let multi = JobFilter {
            location: Some("Paris, Nantes".to_string()),
            ..Default::default()
        };
        let multi_res = filter_and_rank_jobs(&jobs, &multi, Utc::now()).expect("valid");
        assert_eq!(multi_res.total, 2);

        let idf = JobFilter {
            location: Some("IDF".to_string()),
            ..Default::default()
        };
        let idf_res = filter_and_rank_jobs(&jobs, &idf, Utc::now()).expect("valid");
        assert_eq!(idf_res.total, 2);

        let bretagne = JobFilter {
            location: Some("Bretagne".to_string()),
            ..Default::default()
        };
        let br_res = filter_and_rank_jobs(&jobs, &bretagne, Utc::now()).expect("valid");
        assert_eq!(br_res.total, 1);
        assert_eq!(br_res.items[0].company.name, "D");

        let herouville = sample_offer(
            Platform::HelloWork,
            "Rust Dev",
            "H",
            "Hérouville-Saint-Clair - 14",
            None,
            None,
            &[],
        );
        let h_res = filter_and_rank_jobs(
            &[herouville],
            &JobFilter {
                location: Some("Hérouvilles".to_string()),
                ..Default::default()
            },
            Utc::now(),
        )
        .expect("valid");
        assert_eq!(h_res.total, 1);
    }

    #[test]
    fn filter_respects_search_id_and_excludes_expired_ttl() {
        let now = Utc::now();
        let sid_a = uuid::Uuid::new_v4();
        let sid_b = uuid::Uuid::new_v4();

        let mut active_a = sample_offer(
            Platform::LinkedIn,
            "Rust Dev A",
            "CoA",
            "Paris",
            None,
            None,
            &[],
        );
        active_a.search_id = Some(sid_a);
        active_a.expires_at = Some(now + chrono::Duration::days(14));

        let mut expired_a = sample_offer(
            Platform::FreeWork,
            "Rust Dev Expired",
            "CoExp",
            "Paris",
            None,
            None,
            &[],
        );
        expired_a.search_id = Some(sid_a);
        expired_a.expires_at = Some(now - chrono::Duration::seconds(5));

        let mut active_b = sample_offer(
            Platform::HelloWork,
            "Python Dev B",
            "CoB",
            "Lyon",
            None,
            None,
            &[],
        );
        active_b.search_id = Some(sid_b);
        active_b.expires_at = Some(now + chrono::Duration::days(14));

        let jobs = vec![active_a, expired_a, active_b];

        let all_res = filter_and_rank_jobs(&jobs, &JobFilter::default(), now).expect("valid");
        assert_eq!(all_res.total, 2);

        let only_a = JobFilter {
            search_id: Some(sid_a),
            ..Default::default()
        };
        let a_res = filter_and_rank_jobs(&jobs, &only_a, now).expect("valid");
        assert_eq!(a_res.total, 1);
        assert_eq!(a_res.items[0].company.name, "CoA");
    }
}
