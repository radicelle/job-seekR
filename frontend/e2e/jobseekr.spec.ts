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

test("renders WASM DDD metadata, all 8 platforms, and job cards", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByRole("heading", { name: /job-seekR/i })).toBeVisible();
  await expect(page.getByTestId("wasm-badge")).toContainText("WASM");

  // All 8 platforms from Rust WASM domain_metadata()
  for (const name of [
    "LinkedIn",
    "Welcome to the Jungle",
    "HelloWork",
    "APEC",
    "Free-Work",
    "France Travail",
    "Cadremploi",
    "Meteojob",
  ]) {
    await expect(page.getByTestId("platform-filters")).toContainText(name);
  }

  await expect(page.getByTestId("job-card")).toHaveCount(3);
  await expect(page.getByText("Staff Rust Backend Engineer")).toBeVisible();
});

test("filters jobs in real time via Rust WASM DDD engine and resets cleanly", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("job-card")).toHaveCount(3);

  // Keyword filter
  await page.getByPlaceholder(/poste, compétence, entreprise/i).fill("WebAssembly");
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Architecte Rust & WebAssembly")).toBeVisible();

  // Reset filters
  await page.getByRole("button", { name: /réinitialiser/i }).click();
  await expect(page.getByTestId("job-card")).toHaveCount(3);

  // Contract type + min salary filter
  await page.getByLabel("Freelance").check();
  await expect(page.getByTestId("job-card")).toHaveCount(1);
  await expect(page.getByText("Ledger")).toBeVisible();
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

test("triggers scrape across French platforms and displays result toast", async ({ page }) => {
  await page.goto("/");

  await page.getByRole("button", { name: /scraper toutes les plateformes/i }).click();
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
