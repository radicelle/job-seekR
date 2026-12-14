import { useCallback, useEffect, useMemo, useState } from "react";
import { FilterSidebar } from "./components/FilterSidebar";
import { Header } from "./components/Header";
import { JobDetailDrawer } from "./components/JobDetailDrawer";
import { JobList } from "./components/JobList";
import { PlatformStatusBar } from "./components/PlatformStatusBar";
import { SearchBar } from "./components/SearchBar";
import {
  DOMAIN_FOCUS_STORAGE_KEY,
  WelcomeOnboarding,
  type DomainFocusPreference,
} from "./components/WelcomeOnboarding";
import { useWasmDomain } from "./hooks/useWasmDomain";
import { fetchJobs, fetchPlatforms, triggerScrapeAll } from "./services/api";
import {
  DEFAULT_FILTER,
  type JobFilter,
  type JobOffer,
  type PlatformStatus,
  type SearchFacets,
} from "./types/domain";

const EMPTY_FACETS: SearchFacets = {
  platforms: [],
  contract_types: [],
  remote_policies: [],
  experience_levels: [],
  top_skills: [],
};

function loadSavedDomainFocus(): DomainFocusPreference | null {
  try {
    const raw = window.localStorage.getItem(DOMAIN_FOCUS_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as DomainFocusPreference;
    return parsed && typeof parsed.query === "string" ? parsed : null;
  } catch {
    return null;
  }
}

export function App() {
  const { ready: wasmReady, metadata, filterJobs } = useWasmDomain();
  const [domainFocus, setDomainFocus] = useState<DomainFocusPreference | null>(
    loadSavedDomainFocus
  );
  const [allJobs, setAllJobs] = useState<JobOffer[]>([]);
  const [platforms, setPlatforms] = useState<PlatformStatus[]>([]);
  const [filter, setFilter] = useState<JobFilter>(DEFAULT_FILTER);
  const [loading, setLoading] = useState(true);
  const [scraping, setScraping] = useState(false);
  const [scrapeToast, setScrapeToast] = useState<string | null>(null);
  const [selectedJob, setSelectedJob] = useState<JobOffer | null>(null);
  const [mobileFiltersOpen, setMobileFiltersOpen] = useState(false);

  const loadInitialData = useCallback(async (activeFilter?: JobFilter) => {
    setLoading(true);
    try {
      const queryFilter = activeFilter
        ? { ...activeFilter, page: 1, page_size: 100 }
        : { ...DEFAULT_FILTER, page_size: 100 };
      const [jobsRes, platRes] = await Promise.all([
        fetchJobs(queryFilter),
        fetchPlatforms(),
      ]);
      setAllJobs(jobsRes.items);
      setPlatforms(platRes);
    } catch {
      // Backend optional when exploring offline
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (domainFocus !== null) {
      void loadInitialData();
    }
  }, [domainFocus, loadInitialData]);

  // Execute generic filtering & ranking in Rust WebAssembly DDD core!
  const wasmResult = useMemo(() => {
    if (!wasmReady) return null;
    return filterJobs(allJobs, filter);
  }, [wasmReady, filterJobs, allJobs, filter]);

  const displayedJobs = wasmResult?.items ?? allJobs;
  const totalCount = wasmResult?.total ?? displayedJobs.length;
  const facets = wasmResult?.facets ?? EMPTY_FACETS;

  const handleCompleteOnboarding = async (pref: DomainFocusPreference) => {
    try {
      window.localStorage.setItem(DOMAIN_FOCUS_STORAGE_KEY, JSON.stringify(pref));
    } catch {
      // Ignore storage errors in restricted environments
    }
    setDomainFocus(pref);
    setFilter({
      ...DEFAULT_FILTER,
      location:
        pref.location && pref.location.toLowerCase() !== "france"
          ? pref.location
          : null,
    });
    setScraping(true);
    setScrapeToast(null);
    try {
      const report = await triggerScrapeAll(
        pref.query,
        pref.location,
        pref.platforms
      );
      setScrapeToast(
        `Recherche "${pref.label}" lancée : ${report.total_found} offres trouvées.`
      );
      await loadInitialData();
    } catch {
      setScrapeToast("Impossible de charger les offres pour le moment.");
    } finally {
      setScraping(false);
    }
  };

  const handleChangeDomain = () => {
    try {
      window.localStorage.removeItem(DOMAIN_FOCUS_STORAGE_KEY);
    } catch {
      // Ignore storage errors
    }
    setDomainFocus(null);
  };

  const handleTriggerScrape = async () => {
    setScraping(true);
    setScrapeToast(null);
    try {
      const rawLoc = filter.location?.trim() || domainFocus?.location || null;
      const scrapeLocation = rawLoc
        ? rawLoc.split(/[,;|]/)[0]?.trim() || "France"
        : null;
      const report = await triggerScrapeAll(
        filter.query || domainFocus?.query || null,
        scrapeLocation,
        filter.platforms.length > 0
          ? filter.platforms
          : domainFocus?.platforms ?? null
      );
      setScrapeToast(
        `Recherche terminée : ${report.total_found} offres trouvées.`
      );
      await loadInitialData(filter);
    } catch {
      setScrapeToast("Impossible de charger les offres pour le moment.");
    } finally {
      setScraping(false);
    }
  };

  const resetFilters = () => setFilter(DEFAULT_FILTER);

  if (domainFocus === null) {
    return (
      <WelcomeOnboarding
        scraping={scraping}
        onComplete={(pref) => void handleCompleteOnboarding(pref)}
      />
    );
  }

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <Header
        scraping={scraping}
        onTriggerScrape={handleTriggerScrape}
        activeDomainLabel={domainFocus.label}
        onChangeDomain={handleChangeDomain}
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
            setFilter((prev) => ({ ...prev, page: 1, query: q || null }))
          }
          onLocationChange={(loc) =>
            setFilter((prev) => ({ ...prev, page: 1, location: loc || null }))
          }
          onSortChange={(sort_by) =>
            setFilter((prev) => ({ ...prev, page: 1, sort_by }))
          }
          onSearchSubmit={handleTriggerScrape}
          onToggleMobileFilters={() => setMobileFiltersOpen(true)}
        />

        <PlatformStatusBar platforms={platforms} />

        <div className="flex items-start gap-6">
          <FilterSidebar
            metadata={metadata}
            filter={filter}
            facets={facets}
            mobileOpen={mobileFiltersOpen}
            onCloseMobile={() => setMobileFiltersOpen(false)}
            onChangeFilter={setFilter}
            onReset={resetFilters}
          />

          <div className="min-w-0 flex-1">
            <JobList
              jobs={displayedJobs}
              loading={loading}
              onSelectJob={setSelectedJob}
              onResetFilters={resetFilters}
            />
          </div>
        </div>
      </main>

      <JobDetailDrawer job={selectedJob} onClose={() => setSelectedJob(null)} />
    </div>
  );
}

export default App;
