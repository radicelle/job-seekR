# job-seekR

High-performance, modern French pure-player job aggregator built with **Rust (Edition 2024, DDD / Hexagonal Architecture)**, **WebAssembly** shared domain logic, **PostgreSQL**, **Code-First OpenAPI 3.1 (`utoipa`)**, **Criterion** benchmarks, **Testcontainers**, and a **React + TypeScript + Tailwind** frontend tested with **Playwright (TDD)**.

## Supported Platforms

- **LinkedIn** (`linkedin`)
- **Welcome to the Jungle** (`welcome_to_the_jungle`)
- **HelloWork** (`hello_work`)
- **APEC** (`apec`)
- **Free-Work** (`free_work`)
- **France Travail** (`france_travail`)
- **Cadremploi** (`cadremploi`)
- **Meteojob** (`meteojob`)
- **Remotive** (`remotive`)
- **Arbeitnow** (`arbeitnow`)
- **Jobicy** (`jobicy`)
- **Adzuna** (`adzuna`)
- **RemoteOK** (`remote_ok`)

## Screenshots

### 1. One-Time Domain Onboarding
![One-Time Domain Onboarding](docs/screenshots/01-welcome-onboarding.png)

### 2. Dashboard & Sub-Millisecond Rust WASM DDD Filtering
![Dashboard with Rust WASM DDD Filtering](docs/screenshots/02-dashboard-wasm-filters.png)

### 3. Job Detail Drawer
![Job Detail Drawer](docs/screenshots/03-job-detail-drawer.png)

> Regenerate annotated screenshots against a running stack (`http://localhost:3000`) via `cd frontend && node scripts/capture-screenshots.mjs`.

## Key Features

- **Parallel Multi-Criteria Scraping & Search Sessions (14-Day TTL)**: `POST /api/v1/scrapes` accepts a `criteria` list (`[{ query, location, platforms }, ...]`) executed concurrently across platforms under a single `search_id` (`search_sessions`). Every stored offer in `job_offers` is tagged with `search_id`, `search_criteria` (`JSONB`), and `expires_at` (14-day default TTL). Expired rows are automatically purged on each scrape and excluded from search results, and `POST /api/v1/jobs/search` / `GET /api/v1/jobs` support filtering by `search_id`.
- **Multi-City & French Zone Location Filtering**: Supports comma/semicolon-separated cities (`Paris, Lyon`) and French regions/zones (`IDF`, `Île-de-France`, `Bretagne`, `PACA`, `Auvergne-Rhône-Alpes`, `Occitanie`, `Nouvelle-Aquitaine`, `Pays de la Loire`, `Hauts-de-France`, `Grand Est`, `Normandie`, `Remote`) consistently across PostgreSQL and the shared Rust WASM engine.
- **One-Time Domain Onboarding**: Focuses the initial search on a chosen domain, location, and target platforms before triggering live requests to avoid rate limiting.
- **Type-Safe URL Routing & History Preservation (`@tanstack/react-router`)**: Routes (`/welcome`, `/jobs`, `/jobs/$jobId`, `/integrations`) keep all filter facets, sort order, dedicated **Full Remote** tab (`?tab=remote`), and pagination (`Précédent` / `Suivant`) synchronized with URL search params while preserving loaded state in `JobsStoreContext` across browser Back/Forward and reloads.
- **Encrypted In-App OAuth2 & API Connections (`/integrations`)**: Connect official **France Travail API v2** (`OAuth2 client_credentials`), **Adzuna France** (`app_id` / `app_key`), and **LinkedIn (OAuth2 Officiel)** directly from the UI. Credentials are verified live, encrypted server-side with **AES-256-GCM** (`CREDENTIAL_VAULT_KEY`) in PostgreSQL, and never returned in plain text to the browser.

## Architecture

- **`crates/domain`**: Pure DDD domain core (`JobOffer`, `Platform`, `JobFilter`, `SalaryRange` invariants, `filter_and_rank_jobs`, `deduplicate_offers`, `compute_facets`, ports). Zero I/O dependencies; compiles natively and to `wasm32-unknown-unknown`.
- **`crates/wasm`**: `wasm-bindgen` (`0.2.100`) bridge compiling the exact same Rust DDD filtering, ranking, facet computation, validation, and deduplication into `frontend/src/wasm/` for sub-millisecond client-side execution.
- **`crates/application`**: Pure use-cases (`SearchJobsUseCase`, `GetJobUseCase`, `ScrapePlatformsUseCase` with bounded concurrency, `ListPlatformsUseCase`, `GetScrapeHistoryUseCase`, `SeedDemoJobsUseCase`).
- **`crates/infrastructure`**: PostgreSQL repositories (`sqlx` + French full-text & GIN indexes + migrations), in-memory repositories, and 7 French pure-player HTML / `schema.org/JobPosting` JSON-LD scrapers with respectful HTTP 403/429/challenge detection.
- **`crates/api`**: Axum 0.8 + Tower middleware + code-first OpenAPI 3.1 (`utoipa` + `utoipa-axum` + `utoipa-scalar` at `/docs` and `/api-docs/openapi.json`).
- **`frontend/`**: Component-based React 19 + TypeScript + Tailwind CSS v4 UI powered by the compiled Rust WASM DDD module and verified end-to-end with Playwright.

## Quick Start

### 1. Build the Shared Rust WASM Module
```powershell
.\scripts\build-wasm.ps1
```

### 2. Run Backend & PostgreSQL (Docker Compose)
```bash
docker compose up --build
```
- Frontend: http://localhost:3000
- Backend API: http://localhost:8080
- Interactive OpenAPI 3.1 Docs (Scalar): http://localhost:8080/docs
- OpenAPI 3.1 JSON: http://localhost:8080/api-docs/openapi.json

### 3. Export Code-First OpenAPI 3.1 Spec
```bash
cargo run -p jobseekr-api -- --export-openapi openapi.json
```

### 4. Tests & Benchmarks
```bash
# Rust unit, wiremock scraper, and Axum oneshot + OpenAPI 3.1 tests
cargo test --workspace --exclude jobseekr-wasm -- --skip postgres_testcontainer

# Isolated PostgreSQL Testcontainers integration test (requires Docker)
cargo test -p jobseekr-infrastructure --test postgres_testcontainers

# Criterion benchmarks
cargo bench --bench domain_bench
cargo bench --bench scraper_bench

# Frontend build & Playwright TDD suite
cd frontend
npm run build
npx playwright test
```
