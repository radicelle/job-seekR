CREATE TABLE IF NOT EXISTS search_sessions (
    id UUID PRIMARY KEY,
    criteria JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_search_sessions_expires_at
    ON search_sessions (expires_at);

ALTER TABLE job_offers
    ADD COLUMN IF NOT EXISTS search_id UUID REFERENCES search_sessions(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS search_criteria JSONB,
    ADD COLUMN IF NOT EXISTS expires_at TIMESTAMPTZ NOT NULL DEFAULT (NOW() + INTERVAL '14 days');

CREATE INDEX IF NOT EXISTS idx_job_offers_search_id
    ON job_offers (search_id);

CREATE INDEX IF NOT EXISTS idx_job_offers_expires_at
    ON job_offers (expires_at);

ALTER TABLE scrape_runs
    ADD COLUMN IF NOT EXISTS search_id UUID REFERENCES search_sessions(id) ON DELETE SET NULL;
