import { useCallback, useEffect, useState } from "react";
import init, {
  domain_metadata,
  filter_and_rank_jobs,
} from "../wasm/jobseekr_wasm";
import type {
  DomainMetadata,
  JobFilter,
  JobOffer,
  JobSearchResponse,
} from "../types/domain";

export function useWasmDomain() {
  const [ready, setReady] = useState(false);
  const [metadata, setMetadata] = useState<DomainMetadata | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    init()
      .then(() => {
        if (!active) return;
        const meta = domain_metadata() as DomainMetadata;
        setMetadata(meta);
        setReady(true);
      })
      .catch((err: unknown) => {
        if (!active) return;
        setError(err instanceof Error ? err.message : String(err));
      });
    return () => {
      active = false;
    };
  }, []);

  const filterJobs = useCallback(
    (jobs: JobOffer[], filter: JobFilter): JobSearchResponse | null => {
      if (!ready) return null;
      try {
        return filter_and_rank_jobs(jobs, filter) as JobSearchResponse;
      } catch {
        return null;
      }
    },
    [ready]
  );

  return { ready, metadata, error, filterJobs };
}
