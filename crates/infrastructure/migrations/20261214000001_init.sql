-- Initial Postgres schema for job-seekR
CREATE TABLE IF NOT EXISTS job_offers (
    id UUID PRIMARY KEY,
    dedup_key TEXT UNIQUE NOT NULL,
    platform TEXT NOT NULL,
    external_id TEXT NOT NULL,
    title TEXT NOT NULL,
    company_name TEXT NOT NULL,
    company_logo_url TEXT,
    company_website TEXT,
    company_industry TEXT,
    description TEXT NOT NULL,
    city TEXT NOT NULL,
    department TEXT,
    region TEXT,
    country TEXT NOT NULL DEFAULT 'France',
    contract_type TEXT NOT NULL,
    remote_policy TEXT NOT NULL,
    experience_level TEXT NOT NULL,
    salary_min_eur INTEGER,
    salary_max_eur INTEGER,
    skills TEXT[] NOT NULL DEFAULT '{}',
    url TEXT NOT NULL,
    published_at TIMESTAMPTZ NOT NULL,
    scraped_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_job_offers_platform_published
    ON job_offers (platform, published_at DESC);

CREATE INDEX IF NOT EXISTS idx_job_offers_contract_remote
    ON job_offers (contract_type, remote_policy);

CREATE INDEX IF NOT EXISTS idx_job_offers_salary
    ON job_offers (salary_min_eur, salary_max_eur);

CREATE INDEX IF NOT EXISTS idx_job_offers_skills_gin
    ON job_offers USING GIN (skills);

CREATE INDEX IF NOT EXISTS idx_job_offers_fts_french
    ON job_offers USING GIN (
        to_tsvector('french', title || ' ' || company_name || ' ' || description)
    );

CREATE TABLE IF NOT EXISTS scrape_runs (
    id UUID PRIMARY KEY,
    platform TEXT NOT NULL,
    status TEXT NOT NULL,
    jobs_found INTEGER NOT NULL,
    jobs_upserted INTEGER NOT NULL,
    duration_ms BIGINT NOT NULL,
    error_message TEXT,
    started_at TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_scrape_runs_platform_started
    ON scrape_runs (platform, started_at DESC);
