import { expect, test } from "@playwright/test";

const MOCK_JOBS = [
  {
    id: "11111111-1111-5111-8111-111111111111",
    platform: "welcome_to_the_jungle",
    external_id: "wttj-1",
    title: "Staff Rust Backend Engineer",
    company: {
      name: "Qonto",
      logo_url: null,
      website: null,
      industry: "FinTech",
    },
    description:
      "Construisez le cœur bancaire haute performance de Qonto en Rust avec une architecture DDD stricte.",
    location: {
      city: "Paris",
      department: "75",
      region: "Île-de-France",
      country: "France",
    },
    contract_type: "cdi",
    remote_policy: "hybrid",
    experience_level: "lead",
    salary: { min_eur: 80000, max_eur: 100000 },
    skills: ["Rust", "PostgreSQL", "Axum"],
    url: "https://www.welcometothejungle.com/fr/companies/qonto/jobs/staff-rust",
    published_at: "2026-12-12T10:00:00Z",
    scraped_at: "2026-12-14T10:00:00Z",
  },
  {
    id: "22222222-2222-5222-8222-222222222222",
    platform: "free_work",
    external_id: "fw-1",
    title: "Architecte Rust & WebAssembly",
    company: {
      name: "Ledger",
      logo_url: null,
      website: null,
      industry: "Security",
    },
    description:
      "Mission freelance longue durée : partage du modèle métier Rust vers le navigateur via WebAssembly.",
    location: {
      city: "Paris",
      department: "75",
      region: "Île-de-France",
      country: "France",
    },
    contract_type: "freelance",
    remote_policy: "full_remote",
    experience_level: "senior",
    salary: { min_eur: 95000, max_eur: 120000 },
    skills: ["Rust", "WebAssembly", "React"],
    url: "https://www.free-work.com/fr/tech-it/rust-wasm",
    published_at: "2026-12-13T10:00:00Z",
    scraped_at: "2026-12-14T10:00:00Z",
  },
  {
    id: "33333333-3333-5333-8333-333333333333",
    platform: "hello_work",
    external_id: "hw-1",
    title: "Développeur Fullstack React / TypeScript",
    company: {
      name: "Doctolib",
      logo_url: null,
      website: null,
      industry: "HealthTech",
    },
    description: "Équipe produit santé numérique à Nantes avec tests Playwright en TDD.",
    location: {
      city: "Nantes",
      department: "44",
      region: "Pays de la Loire",
      country: "France",
    },
    contract_type: "cdi",
    remote_policy: "hybrid",
    experience_level: "mid",
    salary: { min_eur: 52000, max_eur: 64000 },
    skills: ["React", "TypeScript", "Playwright"],
    url: "https://www.hellowork.com/fr-fr/emplois/doctolib-react.html",
    published_at: "2026-12-11T10:00:00Z",
    scraped_at: "2026-12-14T10:00:00Z",
  },
];

const MOCK_PLATFORMS = [
  {
    platform: "welcome_to_the_jungle",
    display_name: "Welcome to the Jungle",
    base_url: "https://www.welcometothejungle.com",
    focus_area: "Tech, startups & culture-first companies",
    job_count: 1,
    last_status: "success",
    last_scraped_at: "2026-12-14T10:00:00Z",
  },
  {
    platform: "hello_work",
    display_name: "HelloWork",
    base_url: "https://www.hellowork.com",
    focus_area: "Generalist French regional & national market",
    job_count: 1,
    last_status: "success",
    last_scraped_at: "2026-12-14T10:00:00Z",
  },
  {
    platform: "apec",
    display_name: "APEC",
    base_url: "https://www.apec.fr",
    focus_area: "Executive & cadre roles across France",
    job_count: 0,
    last_status: null,
    last_scraped_at: null,
  },
  {
    platform: "free_work",
    display_name: "Free-Work",
    base_url: "https://www.free-work.com",
    focus_area: "IT freelance, consulting & tech CDI",
    job_count: 1,
    last_status: "success",
    last_scraped_at: "2026-12-14T10:00:00Z",
  },
  {
    platform: "france_travail",
    display_name: "France Travail",
    base_url: "https://candidat.francetravail.fr",
    focus_area: "National public employment aggregator",
    job_count: 0,
    last_status: null,
    last_scraped_at: null,
  },
  {
    platform: "cadremploi",
    display_name: "Cadremploi",
    base_url: "https://www.cadremploi.fr",
    focus_area: "Senior management & specialized cadres",
    job_count: 0,
    last_status: null,
    last_scraped_at: null,
  },
  {
    platform: "meteojob",
    display_name: "Meteojob",
    base_url: "https://www.meteojob.com",
    focus_area: "AI-matched French cross-sector roles",
    job_count: 0,
    last_status: null,
    last_scraped_at: null,
  },
];

async function mockApiRoutes(page: import("@playwright/test").Page) {
  await page.route("**/api/v1/jobs/search", async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        items: MOCK_JOBS,
        total: MOCK_JOBS.length,
        page: 1,
        page_size: 24,
        facets: {
          platforms: [],
          contract_types: [],
          remote_policies: [],
          experience_levels: [],
          top_skills: [],
        },
        elapsed_ms: 1,
      }),
    });
  });

  await page.route("**/api/v1/platforms", async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(MOCK_PLATFORMS),
    });
  });

  await page.route("**/api/v1/scrapes", async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        total_found: 3,
        total_upserted: 3,
        runs: [
          {
            id: "44444444-4444-4444-8444-444444444444",
            platform: "welcome_to_the_jungle",
            status: "success",
            jobs_found: 1,
            jobs_upserted: 1,
            duration_ms: 85,
            error_message: null,
            started_at: "2026-12-14T10:00:00Z",
            finished_at: "2026-12-14T10:00:01Z",
          },
        ],
      }),
    });
  });
}

test.describe("One-time Welcome Onboarding", () => {
  test("persists domain choice and triggers focused scrape once", async ({ page }) => {
    await mockApiRoutes(page);
    let scrapePayload: {
      query?: string | null;
      location?: string | null;
      platforms?: string[] | null;
    } = {};
    await page.route("**/api/v1/scrapes", async (route) => {
      scrapePayload = route.request().postDataJSON() as typeof scrapePayload;
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          total_found: 3,
          total_upserted: 3,
          runs: [],
        }),
      });
    });

    await page.goto("/");
    await expect(page.getByTestId("welcome-onboarding")).toBeVisible();

    await page.getByTestId("domain-card-data_ai").click();
    await page.getByTestId("onboarding-location-input").fill("Paris");
    await page.getByTestId("start-focused-search").click();

    await expect(page.getByTestId("active-domain-pill")).toContainText(
      "Data, IA & Machine Learning"
    );
    expect(scrapePayload.query).toBe("data engineer");
    expect(scrapePayload.location).toBe("Paris");
    expect(Array.isArray(scrapePayload.platforms)).toBe(true);
    expect((scrapePayload.platforms ?? []).length).toBeGreaterThan(0);

    await page.reload();
    await expect(page.getByTestId("welcome-onboarding")).toHaveCount(0);
    await expect(page.getByTestId("active-domain-pill")).toContainText(
      "Data, IA & Machine Learning"
    );
  });
});

test.describe("Dashboard", () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      window.localStorage.setItem(
        "jobseekr_domain_focus",
        JSON.stringify({
          domainId: "dev",
          label: "Développement & Software",
          query: "développeur",
          location: "France",
          platforms: ["linkedin", "free_work", "hello_work", "meteojob"],
        })
      );
    });
    await mockApiRoutes(page);
  });

test("renders clean user-facing UI without dev jargon, all 8 platforms, and job cards", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByRole("heading", { name: /job-seekR/i })).toBeVisible();
  await expect(page.getByTestId("search-submit-btn")).toBeVisible();

  const chromeText =
    (await page.locator("header").innerText()) +
    "\n" +
    (await page.locator("aside").innerText());
  expect(chromeText).not.toMatch(/WASM|DDD|Scraper|Scraping|OpenAPI|pure-player|Filtres génériques/i);

  // All 13 platforms
  for (const name of [
    "LinkedIn",
    "Welcome to the Jungle",
    "HelloWork",
    "APEC",
    "Free-Work",
    "France Travail",
    "Cadremploi",
    "Meteojob",
    "Remotive",
    "Arbeitnow",
    "Jobicy",
    "Adzuna",
    "RemoteOK",
  ]) {
    await expect(page.getByTestId("platform-filters")).toContainText(name);
  }

  await expect(page.getByTestId("job-card")).toHaveCount(3);
  await expect(page.getByText("Staff Rust Backend Engineer")).toBeVisible();
});

test("filters jobs across every filter dimension (keyword, multi-city, zone, platform, contract, remote, experience, salary, sort, reset)", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.getByTestId("job-card")).toHaveCount(3);

  // 1. Keyword filter
  await page.getByPlaceholder(/poste, compétence, entreprise/i).fill("WebAssembly");
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Architecte Rust & WebAssembly")).toBeVisible();
  await page.getByRole("button", { name: /réinitialiser/i }).click();
  await expect(page.getByTestId("job-card")).toHaveCount(3);

  // 2. Multi-city location filter ("Paris, Nantes") & single city ("Nantes")
  const locInput = page.getByPlaceholder(/villes ou zones/i);
  await locInput.fill("Paris, Nantes");
  await expect(page.getByTestId("job-card")).toHaveCount(3);
  await locInput.fill("Nantes");
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Doctolib")).toBeVisible();

  // 3. French zone/region location filter ("IDF" matches Paris, excludes Nantes)
  await locInput.fill("IDF");
  await expect(page.getByTestId("job-card")).toHaveCount(2);
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 4. Platform checkbox filter (single & multi-select)
  const platformBox = page.getByTestId("platform-filters");
  await platformBox.getByLabel("Free-Work").check();
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Ledger")).toBeVisible();
  await platformBox.getByLabel("HelloWork").check();
  await expect(page.getByTestId("job-card")).toHaveCount(2);
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 5. Contract type checkbox filter
  await page.getByLabel("Freelance").check();
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Ledger")).toBeVisible();
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 6. Remote policy checkbox filter
  await page.getByLabel("Full Remote").check();
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Ledger")).toBeVisible();
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 7. Experience level pill toggle
  await page.getByRole("button", { name: "Confirmé", exact: true }).click();
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Doctolib")).toBeVisible();
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 8. Minimum annual salary slider
  await page.getByTestId("salary-slider").fill("105000");
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Ledger")).toBeVisible();
  await page.getByRole("button", { name: /réinitialiser/i }).click();

  // 9. Sort order (salary_desc puts Ledger 95k-120k first)
  await page.getByLabel("Trier les offres").selectOption("salary_desc");
  await expect(page.getByTestId("job-card").first()).toContainText("Ledger");
});

test("Rechercher button applies all active filters and triggers focused search", async ({
  page,
}) => {
  let lastScrapeBody: Record<string, unknown> | null = null;
  let lastSearchBody: Record<string, unknown> | null = null;

  await page.route("**/api/v1/scrapes", async (route) => {
    lastScrapeBody = route.request().postDataJSON() as Record<string, unknown>;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ total_found: 3, total_upserted: 3, runs: [] }),
    });
  });

  await page.route("**/api/v1/jobs/search", async (route) => {
    lastSearchBody = route.request().postDataJSON() as Record<string, unknown>;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        items: MOCK_JOBS,
        total: MOCK_JOBS.length,
        page: 1,
        page_size: 24,
        facets: {
          platforms: [],
          contract_types: [],
          remote_policies: [],
          experience_levels: [],
          top_skills: [],
        },
        elapsed_ms: 1,
      }),
    });
  });

  await page.goto("/");
  await page.getByPlaceholder(/poste, compétence, entreprise/i).fill("Rust");
  await page.getByPlaceholder(/villes ou zones/i).fill("Paris, Nantes");
  await page.getByLabel("Freelance").check();

  await page.getByTestId("search-submit-btn").click();
  await expect(page.getByTestId("scrape-toast")).toContainText("3 offres");

  expect(lastScrapeBody).toMatchObject({
    query: "Rust",
    location: "Paris",
  });
  expect(lastSearchBody).toMatchObject({
    query: "Rust",
    location: "Paris, Nantes",
    contract_types: ["freelance"],
  });
});

test("opens job detail drawer with salary, skills, and apply link", async ({ page }) => {
  await page.goto("/");

  await page.getByText("Staff Rust Backend Engineer").click();
  const drawer = page.getByRole("dialog");
  await expect(drawer).toBeVisible();
  await expect(drawer).toContainText("Qonto");
  await expect(drawer).toContainText("80 000 €");
  await expect(drawer.getByRole("link", { name: /postuler/i })).toHaveAttribute(
    "href",
    "https://www.welcometothejungle.com/fr/companies/qonto/jobs/staff-rust"
  );
});

test("triggers refresh offers button and displays result toast", async ({ page }) => {
  await page.goto("/");

  await page.getByTestId("refresh-offers-btn").click();
  await expect(page.getByTestId("scrape-toast")).toContainText("3 offres");
});

test("responsive mobile layout has collapsible filter drawer and no horizontal overflow", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await page.goto("/");

  await expect(page.getByTestId("job-card")).toHaveCount(3);
  const hasOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth
  );
  expect(hasOverflow).toBe(false);

  await page.getByRole("button", { name: /filtres/i }).click();
  await expect(page.getByTestId("platform-filters").last()).toBeVisible();
});
});

test.describe("TanStack Router & History State Preservation", () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      window.localStorage.setItem(
        "jobseekr_domain_focus",
        JSON.stringify({
          domainId: "dev",
          label: "Développement & Software",
          query: "développeur",
          location: "France",
          platforms: ["linkedin", "free_work", "hello_work", "meteojob"],
        })
      );
    });
    await mockApiRoutes(page);
  });

  test("preserves and restores filter states across browser Back and Forward", async ({
    page,
  }) => {
    await page.goto("/jobs");
    await expect(page.getByTestId("job-card")).toHaveCount(3);

    // Step 1: select Freelance -> pushes history entry
    await page.getByLabel("Freelance").check();
    await expect(page.getByTestId("job-card")).toHaveCount(1);
    await expect(page).toHaveURL(/contracts=.*freelance/);

    // Step 2: add CDI -> pushes history entry
    await page.getByLabel("CDI").check();
    await expect(page.getByTestId("job-card")).toHaveCount(3);

    // Back -> returns to Freelance only (1 card)
    await page.goBack();
    await expect(page.getByTestId("job-card")).toHaveCount(1);
    await expect(page.getByText("Ledger")).toBeVisible();

    // Back -> returns to unfiltered /jobs (3 cards)
    await page.goBack();
    await expect(page.getByTestId("job-card")).toHaveCount(3);

    // Forward -> re-applies Freelance (1 card)
    await page.goForward();
    await expect(page.getByTestId("job-card")).toHaveCount(1);
    await expect(page.getByText("Ledger")).toBeVisible();
  });

  test("deep-links job detail drawer with active filters across reload, Back, and Forward", async ({
    page,
  }) => {
    await page.goto("/jobs");
    await page.getByPlaceholder(/villes ou zones/i).fill("IDF");
    await page.getByLabel("CDI").check();
    await expect(page.getByTestId("job-card")).toHaveCount(1);

    // Open job detail -> URL becomes /jobs/<id>?...
    await page.getByText("Staff Rust Backend Engineer").click();
    await expect(page).toHaveURL(/\/jobs\/11111111-1111-5111-8111-111111111111/);
    await expect(page.getByRole("dialog")).toBeVisible();

    // Reload preserves drawer AND filters!
    await page.reload();
    await expect(page.getByRole("dialog")).toBeVisible();
    await expect(page.getByRole("dialog")).toContainText("Qonto");
    await expect(page.getByTestId("job-card")).toHaveCount(1);

    // Browser Back closes drawer while keeping IDF + CDI filters intact
    await page.goBack();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(page.getByTestId("job-card")).toHaveCount(1);
    await expect(page.getByText("Staff Rust Backend Engineer")).toBeVisible();

    // Browser Forward re-opens drawer
    await page.goForward();
    await expect(page.getByRole("dialog")).toBeVisible();
  });

  test("paginates Prev/Next and preserves page + filters across Back and Forward", async ({
    page,
  }) => {
    await page.goto("/jobs?pageSize=2");
    await expect(page.getByTestId("pagination-bar")).toBeVisible();
    await expect(page.getByTestId("pagination-info")).toHaveText("Page 1 / 2");
    await expect(page.getByTestId("job-card")).toHaveCount(2);

    // Next page -> URL has page=2 and 1 remaining job
    await page.getByTestId("pagination-next").click();
    await expect(page).toHaveURL(/page=2/);
    await expect(page.getByTestId("pagination-info")).toHaveText("Page 2 / 2");
    await expect(page.getByTestId("job-card")).toHaveCount(1);

    // Browser Back -> returns to page 1 (2 cards)
    await page.goBack();
    await expect(page.getByTestId("pagination-info")).toHaveText("Page 1 / 2");
    await expect(page.getByTestId("job-card")).toHaveCount(2);

    // Browser Forward -> returns to page 2 (1 card)
    await page.goForward();
    await expect(page.getByTestId("pagination-info")).toHaveText("Page 2 / 2");
    await expect(page.getByTestId("job-card")).toHaveCount(1);

    // Previous button -> returns to page 1
    await page.getByTestId("pagination-prev").click();
    await expect(page.getByTestId("pagination-info")).toHaveText("Page 1 / 2");
    await expect(page.getByTestId("job-card")).toHaveCount(2);
  });

  test("navigates to /welcome via Changer button and supports Back", async ({
    page,
  }) => {
    await page.goto("/jobs");
    await page.getByTestId("change-domain-btn").click();
    await expect(page).toHaveURL(/\/welcome/);
    await expect(page.getByTestId("welcome-onboarding")).toBeVisible();

    await page.goBack();
    await expect(page).toHaveURL(/\/jobs/);
  });

  test("navigates to /integrations, connects and disconnects OAuth2 provider securely", async ({
    page,
  }) => {
    let connected = false;
    await page.route("**/api/v1/integrations", async (route) => {
      if (route.request().method() === "POST") {
        connected = true;
        await route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            provider: "france_travail",
            display_name: "France Travail (API Officielle v2)",
            auth_type: "oauth2_client_credentials",
            connected: true,
            client_id_masked: "PAR_...5678",
            docs_url: "https://francetravail.io/data/api/offres-emploi",
            description: "OAuth2 officiel",
          }),
        });
        return;
      }
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify([
          {
            provider: "france_travail",
            display_name: "France Travail (API Officielle v2)",
            auth_type: "oauth2_client_credentials",
            connected,
            client_id_masked: connected ? "PAR_...5678" : null,
            docs_url: "https://francetravail.io/data/api/offres-emploi",
            description: "OAuth2 officiel",
          },
        ]),
      });
    });
    await page.route("**/api/v1/integrations/*", async (route) => {
      connected = false;
      await route.fulfill({ status: 204 });
    });

    await page.goto("/jobs");
    await page.getByTestId("integrations-nav-btn").click();
    await expect(page).toHaveURL(/\/integrations/);
    await expect(page.getByTestId("integrations-page")).toBeVisible();

    await page.getByTestId("integration-id-france_travail").fill("PAR_jobseekr_12345678");
    await page.getByTestId("integration-secret-france_travail").fill("super_secret_999");
    await page.getByTestId("integration-submit-france_travail").click();

    await expect(page.getByTestId("integration-status-france_travail")).toContainText("PAR_...5678");
    await expect(page.getByTestId("integrations-page")).not.toContainText("super_secret_999");

    await page.getByTestId("integration-disconnect-france_travail").click();
    await expect(page.getByTestId("integration-status-france_travail")).toContainText("Non connecté");

    await page.getByTestId("integrations-back-btn").click();
    await expect(page).toHaveURL(/\/jobs/);
  });

  test("switches between Toutes les offres and Full Remote tab with URL sync and Back/Forward", async ({
    page,
  }) => {
    let remoteScrapeBody: { location?: string; platforms?: string[] } = {};
    await page.route("**/api/v1/scrapes", async (route) => {
      remoteScrapeBody = route.request().postDataJSON() as typeof remoteScrapeBody;
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ total_found: 3, total_upserted: 3, runs: [] }),
      });
    });

    await page.goto("/jobs");
    await expect(page.getByTestId("tab-all")).toContainText("Toutes les offres");
    await expect(page.getByTestId("tab-remote")).toContainText("Full Remote");
    await expect(page.getByTestId("job-card")).toHaveCount(3);

    // Switch to Full Remote tab -> URL gets ?tab=remote and shows only Full Remote offers
    await page.getByTestId("tab-remote").click();
    await expect(page).toHaveURL(/tab=remote/);
    await expect(page.getByTestId("job-card")).toHaveCount(1);
    await expect(page.getByText("Ledger")).toBeVisible();

    // Trigger search in Full Remote tab -> targets remote platforms with location="remote"
    await page.getByTestId("search-submit-btn").click();
    await expect(page.getByTestId("scrape-toast")).toContainText("3 offres");
    expect(remoteScrapeBody).toMatchObject({ location: "remote" });
    expect(remoteScrapeBody.platforms).toEqual(
      expect.arrayContaining(["remotive", "remote_ok", "jobicy", "arbeitnow"])
    );

    // Browser Back -> returns to Toutes les offres (3 cards)
    await page.goBack();
    await expect(page.getByTestId("job-card")).toHaveCount(3);

    // Browser Forward -> returns to Full Remote tab (1 card)
    await page.goForward();
    await expect(page).toHaveURL(/tab=remote/);
    await expect(page.getByTestId("job-card")).toHaveCount(1);
  });
});
