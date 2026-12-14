import { useCallback, useMemo, useState } from "react";
import {
  Outlet,
  createRootRoute,
  createRoute,
  createRouter,
  redirect,
  useNavigate,
  useParams,
  useSearch,
} from "@tanstack/react-router";
import { FilterSidebar } from "./components/FilterSidebar";
import { Header } from "./components/Header";
import { IntegrationsPage } from "./components/IntegrationsPage";
import { JobDetailDrawer } from "./components/JobDetailDrawer";
import { JobList } from "./components/JobList";
import { PlatformStatusBar } from "./components/PlatformStatusBar";
import { SearchBar } from "./components/SearchBar";
import {
  WelcomeOnboarding,
  type DomainFocusPreference,
} from "./components/WelcomeOnboarding";
import {
  JobsStoreProvider,
  loadSavedDomainFocus,
  useJobsStore,
} from "./context/JobsStoreContext";
import {
  DEFAULT_FILTER,
  type ContractType,
  type ExperienceLevel,
  type JobFilter,
  type JobOffer,
  type PlatformSlug,
  type RemotePolicy,
  type SearchFacets,
  type SortBy,
} from "./types/domain";

export type JobsTab = "all" | "remote";

export interface JobSearchParams {
  tab?: JobsTab;
  q?: string;
  loc?: string;
  platforms?: PlatformSlug[];
  contracts?: ContractType[];
  remote?: RemotePolicy[];
  exp?: ExperienceLevel[];
  minSalary?: number;
  sort?: SortBy;
  page?: number;
  pageSize?: number;
  searchId?: string;
}

const REMOTE_PLATFORMS: PlatformSlug[] = [
  "remotive",
  "remote_ok",
  "arbeitnow",
  "jobicy",
  "linkedin",
  "free_work",
  "adzuna",
];

const VALID_PLATFORMS = new Set<PlatformSlug>([
  "linkedin",
  "welcome_to_the_jungle",
  "hello_work",
  "apec",
  "free_work",
  "france_travail",
  "cadremploi",
  "meteojob",
  "remotive",
  "arbeitnow",
  "jobicy",
  "adzuna",
  "remote_ok",
]);
const VALID_CONTRACTS = new Set<ContractType>([
  "cdi",
  "cdd",
  "freelance",
  "internship",
  "apprenticeship",
]);
const VALID_REMOTE = new Set<RemotePolicy>([
  "full_remote",
  "hybrid",
  "on_site",
  "unspecified",
]);
const VALID_EXP = new Set<ExperienceLevel>([
  "junior",
  "mid",
  "senior",
  "lead",
  "executive",
  "unspecified",
]);
const VALID_SORT = new Set<SortBy>(["relevance", "newest", "salary_desc"]);

function parseTypedArray<T extends string>(
  raw: unknown,
  allowed: Set<T>
): T[] | undefined {
  const list = Array.isArray(raw)
    ? raw
    : typeof raw === "string"
      ? raw.split(",")
      : [];
  const valid = list
    .map((v) => String(v).trim() as T)
    .filter((v) => allowed.has(v));
  return valid.length > 0 ? valid : undefined;
}

function parsePositiveInt(raw: unknown): number | undefined {
  const n = typeof raw === "number" ? raw : Number(raw);
  if (!Number.isFinite(n) || n <= 0) return undefined;
  return Math.floor(n);
}

export function validateJobSearch(
  raw: Record<string, unknown>
): JobSearchParams {
  const q =
    typeof raw.q === "string" && raw.q.trim().length > 0
      ? raw.q
      : undefined;
  const loc =
    typeof raw.loc === "string" && raw.loc.trim().length > 0
      ? raw.loc
      : undefined;
  const platforms = parseTypedArray(raw.platforms, VALID_PLATFORMS);
  const contracts = parseTypedArray(raw.contracts, VALID_CONTRACTS);
  const remote = parseTypedArray(raw.remote, VALID_REMOTE);
  const exp = parseTypedArray(raw.exp, VALID_EXP);
  const minSalary = parsePositiveInt(raw.minSalary);
  const sort =
    typeof raw.sort === "string" && VALID_SORT.has(raw.sort as SortBy)
      ? (raw.sort as SortBy)
      : undefined;
  const page = parsePositiveInt(raw.page);
  const pageSize = parsePositiveInt(raw.pageSize);
  const searchId =
    typeof raw.searchId === "string" && raw.searchId.trim().length > 0
      ? raw.searchId.trim()
      : undefined;
  const tab: JobsTab | undefined = raw.tab === "remote" ? "remote" : undefined;

  return {
    ...(tab ? { tab } : {}),
    ...(q ? { q } : {}),
    ...(loc ? { loc } : {}),
    ...(platforms ? { platforms } : {}),
    ...(contracts ? { contracts } : {}),
    ...(remote ? { remote } : {}),
    ...(exp ? { exp } : {}),
    ...(minSalary ? { minSalary } : {}),
    ...(sort && sort !== "relevance" ? { sort } : {}),
    ...(page && page > 1 ? { page } : {}),
    ...(pageSize && pageSize !== DEFAULT_FILTER.page_size ? { pageSize } : {}),
    ...(searchId ? { searchId } : {}),
  };
}

export function searchParamsToFilter(search: JobSearchParams): JobFilter {
  return {
    ...DEFAULT_FILTER,
    query: search.q ?? null,
    location: search.loc ?? null,
    platforms: search.platforms ?? [],
    contract_types: search.contracts ?? [],
    remote_policies: search.remote ?? [],
    experience_levels: search.exp ?? [],
    min_salary_eur: search.minSalary ?? null,
    sort_by: search.sort ?? "relevance",
    page: search.page ?? 1,
    page_size: search.pageSize ?? DEFAULT_FILTER.page_size,
  };
}

export function filterToSearchParams(filter: JobFilter): JobSearchParams {
  return {
    ...(filter.query ? { q: filter.query } : {}),
    ...(filter.location ? { loc: filter.location } : {}),
    ...(filter.platforms.length > 0 ? { platforms: filter.platforms } : {}),
    ...(filter.contract_types.length > 0
      ? { contracts: filter.contract_types }
      : {}),
    ...(filter.remote_policies.length > 0
      ? { remote: filter.remote_policies }
      : {}),
    ...(filter.experience_levels.length > 0
      ? { exp: filter.experience_levels }
      : {}),
    ...(filter.min_salary_eur ? { minSalary: filter.min_salary_eur } : {}),
    ...(filter.sort_by !== "relevance" ? { sort: filter.sort_by } : {}),
    ...(filter.page > 1 ? { page: filter.page } : {}),
    ...(filter.page_size !== DEFAULT_FILTER.page_size
      ? { pageSize: filter.page_size }
      : {}),
  };
}

const EMPTY_FACETS: SearchFacets = {
  platforms: [],
  contract_types: [],
  remote_policies: [],
  experience_levels: [],
  top_skills: [],
};

function WelcomePage() {
  const { scraping, completeOnboarding } = useJobsStore();
  const navigate = useNavigate();

  const handleComplete = async (pref: DomainFocusPreference) => {
    const loc =
      pref.location && pref.location.toLowerCase() !== "france"
        ? pref.location
        : undefined;
    void completeOnboarding(pref);
    await navigate({
      to: "/jobs",
      search: loc ? { loc } : {},
    });
  };

  return (
    <WelcomeOnboarding
      scraping={scraping}
      onComplete={(pref) => void handleComplete(pref)}
    />
  );
}

function JobsDashboardPage() {
  const {
    wasmReady,
    metadata,
    filterJobs,
    domainFocus,
    allJobs,
    platforms,
    loading,
    scraping,
    scrapeToast,
    changeDomain,
    triggerSearch,
  } = useJobsStore();
  const search = useSearch({ from: "/jobs" });
  const navigate = useNavigate();
  const [mobileFiltersOpen, setMobileFiltersOpen] = useState(false);

  const activeTab: JobsTab = search.tab === "remote" ? "remote" : "all";
  const filter = useMemo(() => searchParamsToFilter(search), [search]);
  const effectiveFilter = useMemo<JobFilter>(
    () =>
      activeTab === "remote"
        ? {
            ...filter,
            remote_policies: ["full_remote"],
          }
        : filter,
    [activeTab, filter]
  );

  const wasmResult = useMemo(() => {
    if (!wasmReady) return null;
    return filterJobs(allJobs, effectiveFilter);
  }, [wasmReady, filterJobs, allJobs, effectiveFilter]);

  const displayedJobs = wasmResult?.items ?? allJobs;
  const totalCount = wasmResult?.total ?? displayedJobs.length;
  const facets = wasmResult?.facets ?? EMPTY_FACETS;
  const remoteTotalCount = useMemo(
    () => allJobs.filter((j) => j.remote_policy === "full_remote").length,
    [allJobs]
  );

  const switchTab = useCallback(
    (nextTab: JobsTab) => {
      void navigate({
        to: "/jobs",
        search: {
          ...filterToSearchParams({ ...filter, page: 1 }),
          ...(nextTab === "remote" ? { tab: "remote" as const } : {}),
        },
        replace: false,
      });
    },
    [filter, navigate]
  );

  const updateFilter = useCallback(
    (
      updater: (prev: JobFilter) => JobFilter,
      replace = false
    ) => {
      const next = updater(filter);
      void navigate({
        to: "/jobs",
        search: {
          ...filterToSearchParams(next),
          ...(activeTab === "remote" ? { tab: "remote" as const } : {}),
        },
        replace,
      });
    },
    [filter, activeTab, navigate]
  );

  const resetFilters = useCallback(() => {
    void navigate({
      to: "/jobs",
      search: activeTab === "remote" ? { tab: "remote" as const } : {},
    });
  }, [activeTab, navigate]);

  const handleSelectJob = useCallback(
    (job: JobOffer) => {
      void navigate({
        to: "/jobs/$jobId",
        params: { jobId: job.id },
        search: (prev) => prev,
      });
    },
    [navigate]
  );

  const handleChangeDomain = useCallback(() => {
    changeDomain();
    void navigate({ to: "/welcome" });
  }, [changeDomain, navigate]);

  const handleSearchSubmit = useCallback(() => {
    if (activeTab === "remote") {
      void triggerSearch({
        ...effectiveFilter,
        location: "remote",
        platforms:
          effectiveFilter.platforms.length > 0
            ? effectiveFilter.platforms
            : REMOTE_PLATFORMS,
      });
      return;
    }
    void triggerSearch(effectiveFilter);
  }, [activeTab, triggerSearch, effectiveFilter]);

  const handleOpenIntegrations = useCallback(() => {
    void navigate({ to: "/integrations" });
  }, [navigate]);

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <Header
        scraping={scraping}
        onTriggerScrape={handleSearchSubmit}
        activeDomainLabel={domainFocus?.label ?? null}
        onChangeDomain={handleChangeDomain}
        onOpenIntegrations={handleOpenIntegrations}
      />

      <main className="mx-auto max-w-7xl space-y-5 px-4 py-6 sm:px-6">
        {scrapeToast && (
          <div
            data-testid="scrape-toast"
            className="rounded-xl border border-indigo-200 bg-indigo-50 px-4 py-2.5 text-sm font-medium text-indigo-800"
          >
            {scrapeToast}
          </div>
        )}

        <SearchBar
          query={filter.query ?? ""}
          location={filter.location ?? ""}
          sortBy={filter.sort_by}
          total={totalCount}
          searching={scraping}
          onQueryChange={(q) =>
            updateFilter((prev) => ({ ...prev, page: 1, query: q || null }), true)
          }
          onLocationChange={(loc) =>
            updateFilter(
              (prev) => ({ ...prev, page: 1, location: loc || null }),
              true
            )
          }
          onSortChange={(sort_by) =>
            updateFilter((prev) => ({ ...prev, page: 1, sort_by }), false)
          }
          onSearchSubmit={handleSearchSubmit}
          onToggleMobileFilters={() => setMobileFiltersOpen(true)}
        />

        <PlatformStatusBar platforms={platforms} />

        <div
          role="tablist"
          aria-label="Vue des offres"
          className="inline-flex items-center gap-1 rounded-2xl border border-slate-200 bg-white p-1.5 shadow-xs"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "all"}
            data-testid="tab-all"
            onClick={() => switchTab("all")}
            className={`inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold transition ${
              activeTab === "all"
                ? "bg-indigo-600 text-white shadow-xs"
                : "text-slate-600 hover:bg-slate-100"
            }`}
          >
            Toutes les offres
            <span
              className={`rounded-full px-2 py-0.5 text-[11px] ${
                activeTab === "all"
                  ? "bg-indigo-500 text-white"
                  : "bg-slate-100 text-slate-600"
              }`}
            >
              {allJobs.length}
            </span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "remote"}
            data-testid="tab-remote"
            onClick={() => switchTab("remote")}
            className={`inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold transition ${
              activeTab === "remote"
                ? "bg-emerald-600 text-white shadow-xs"
                : "text-slate-600 hover:bg-slate-100"
            }`}
          >
            Full Remote
            <span
              className={`rounded-full px-2 py-0.5 text-[11px] ${
                activeTab === "remote"
                  ? "bg-emerald-500 text-white"
                  : "bg-emerald-50 text-emerald-700"
              }`}
            >
              {remoteTotalCount}
            </span>
          </button>
        </div>

        <div className="flex items-start gap-6">
          <FilterSidebar
            metadata={metadata}
            filter={effectiveFilter}
            facets={facets}
            mobileOpen={mobileFiltersOpen}
            onCloseMobile={() => setMobileFiltersOpen(false)}
            onChangeFilter={(updater) => {
              const next = updater(filter);
              const isSliderOnly =
                next.min_salary_eur !== filter.min_salary_eur;
              void navigate({
                to: "/jobs",
                search: {
                  ...filterToSearchParams(next),
                  ...(activeTab === "remote" ? { tab: "remote" as const } : {}),
                },
                replace: isSliderOnly,
              });
            }}
            onReset={resetFilters}
          />

          <div className="min-w-0 flex-1">
            <JobList
              jobs={displayedJobs}
              loading={loading}
              page={filter.page}
              pageSize={filter.page_size}
              total={totalCount}
              onPageChange={(nextPage) =>
                updateFilter((prev) => ({ ...prev, page: nextPage }), false)
              }
              onSelectJob={handleSelectJob}
              onResetFilters={resetFilters}
            />
          </div>
        </div>
      </main>

      <Outlet />
    </div>
  );
}

function JobDetailPage() {
  const { jobId } = useParams({ from: "/jobs/$jobId" });
  const { allJobs } = useJobsStore();
  const navigate = useNavigate();

  const selectedJob = useMemo(
    () => allJobs.find((j) => j.id === jobId) ?? null,
    [allJobs, jobId]
  );

  const handleClose = useCallback(() => {
    void navigate({
      to: "/jobs",
      search: (prev) => prev,
    });
  }, [navigate]);

  return <JobDetailDrawer job={selectedJob} onClose={handleClose} />;
}

const rootRoute = createRootRoute({
  component: () => (
    <JobsStoreProvider>
      <Outlet />
    </JobsStoreProvider>
  ),
});

const indexRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  beforeLoad: () => {
    const saved = loadSavedDomainFocus();
    throw redirect({
      to: saved ? "/jobs" : "/welcome",
    });
  },
});

const welcomeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/welcome",
  component: WelcomePage,
});

const jobsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/jobs",
  validateSearch: validateJobSearch,
  component: JobsDashboardPage,
});

const jobDetailRoute = createRoute({
  getParentRoute: () => jobsRoute,
  path: "$jobId",
  component: JobDetailPage,
});

function IntegrationsRoutePage() {
  const navigate = useNavigate();
  return <IntegrationsPage onBack={() => void navigate({ to: "/jobs" })} />;
}

const integrationsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/integrations",
  component: IntegrationsRoutePage,
});

const routeTree = rootRoute.addChildren([
  indexRoute,
  welcomeRoute,
  integrationsRoute,
  jobsRoute.addChildren([jobDetailRoute]),
]);

export const router = createRouter({
  routeTree,
  defaultPreload: "intent",
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
