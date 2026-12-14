import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import {
  DOMAIN_FOCUS_STORAGE_KEY,
  type DomainFocusPreference,
} from "../components/WelcomeOnboarding";
import { useWasmDomain } from "../hooks/useWasmDomain";
import { fetchJobs, fetchPlatforms, triggerScrapeAll } from "../services/api";
import {
  DEFAULT_FILTER,
  type DomainMetadata,
  type JobFilter,
  type JobOffer,
  type JobSearchResponse,
  type PlatformStatus,
} from "../types/domain";

export function loadSavedDomainFocus(): DomainFocusPreference | null {
  try {
    const raw = window.localStorage.getItem(DOMAIN_FOCUS_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as DomainFocusPreference;
    return parsed && typeof parsed.query === "string" ? parsed : null;
  } catch {
    return null;
  }
}

interface JobsStoreValue {
  wasmReady: boolean;
  metadata: DomainMetadata | null;
  filterJobs: (jobs: JobOffer[], filter: JobFilter) => JobSearchResponse | null;
  domainFocus: DomainFocusPreference | null;
  allJobs: JobOffer[];
  platforms: PlatformStatus[];
  loading: boolean;
  scraping: boolean;
  scrapeToast: string | null;
  loadInitialData: (activeFilter?: JobFilter) => Promise<void>;
  completeOnboarding: (pref: DomainFocusPreference) => Promise<void>;
  changeDomain: () => void;
  triggerSearch: (activeFilter: JobFilter) => Promise<void>;
}

const JobsStoreContext = createContext<JobsStoreValue | null>(null);

export function JobsStoreProvider({ children }: { children: ReactNode }) {
  const { ready: wasmReady, metadata, filterJobs } = useWasmDomain();
  const [domainFocus, setDomainFocus] = useState<DomainFocusPreference | null>(
    loadSavedDomainFocus
  );
  const [allJobs, setAllJobs] = useState<JobOffer[]>([]);
  const [platforms, setPlatforms] = useState<PlatformStatus[]>([]);
  const [loading, setLoading] = useState(true);
  const [scraping, setScraping] = useState(false);
  const [scrapeToast, setScrapeToast] = useState<string | null>(null);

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
    if (domainFocus !== null && allJobs.length === 0) {
      void loadInitialData();
    }
  }, [domainFocus, allJobs.length, loadInitialData]);

  const completeOnboarding = useCallback(
    async (pref: DomainFocusPreference) => {
      try {
        window.localStorage.setItem(
          DOMAIN_FOCUS_STORAGE_KEY,
          JSON.stringify(pref)
        );
      } catch {
        // Ignore storage errors in restricted environments
      }
      setDomainFocus(pref);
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
    },
    [loadInitialData]
  );

  const changeDomain = useCallback(() => {
    try {
      window.localStorage.removeItem(DOMAIN_FOCUS_STORAGE_KEY);
    } catch {
      // Ignore storage errors
    }
    setDomainFocus(null);
  }, []);

  const triggerSearch = useCallback(
    async (activeFilter: JobFilter) => {
      setScraping(true);
      setScrapeToast(null);
      try {
        const rawLoc =
          activeFilter.location?.trim() || domainFocus?.location || null;
        const scrapeLocation = rawLoc
          ? rawLoc.split(/[,;|]/)[0]?.trim() || "France"
          : null;
        const report = await triggerScrapeAll(
          activeFilter.query || domainFocus?.query || null,
          scrapeLocation,
          activeFilter.platforms.length > 0
            ? activeFilter.platforms
            : domainFocus?.platforms ?? null
        );
        setScrapeToast(
          `Recherche terminée : ${report.total_found} offres trouvées.`
        );
        await loadInitialData(activeFilter);
      } catch {
        setScrapeToast("Impossible de charger les offres pour le moment.");
      } finally {
        setScraping(false);
      }
    },
    [domainFocus, loadInitialData]
  );

  return (
    <JobsStoreContext.Provider
      value={{
        wasmReady,
        metadata,
        filterJobs,
        domainFocus,
        allJobs,
        platforms,
        loading,
        scraping,
        scrapeToast,
        loadInitialData,
        completeOnboarding,
        changeDomain,
        triggerSearch,
      }}
    >
      {children}
    </JobsStoreContext.Provider>
  );
}

export function useJobsStore(): JobsStoreValue {
  const ctx = useContext(JobsStoreContext);
  if (!ctx) {
    throw new Error("useJobsStore must be used inside JobsStoreProvider");
  }
  return ctx;
}
