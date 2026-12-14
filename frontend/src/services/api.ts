import type {
  JobFilter,
  JobSearchResponse,
  PlatformSlug,
  PlatformStatus,
  ScrapeTriggerReport,
} from "../types/domain";

const BASE = "/api/v1";

export async function fetchJobs(filter: JobFilter): Promise<JobSearchResponse> {
  const resp = await fetch(`${BASE}/jobs/search`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(filter),
  });
  if (!resp.ok) {
    throw new Error(`API error ${resp.status}`);
  }
  return (await resp.json()) as JobSearchResponse;
}

export async function fetchPlatforms(): Promise<PlatformStatus[]> {
  const resp = await fetch(`${BASE}/platforms`);
  if (!resp.ok) {
    throw new Error(`API error ${resp.status}`);
  }
  return (await resp.json()) as PlatformStatus[];
}

export async function triggerScrapeAll(
  query?: string | null,
  location?: string | null,
  platforms?: PlatformSlug[] | null
): Promise<ScrapeTriggerReport> {
  const resp = await fetch(`${BASE}/scrapes`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      platforms: platforms && platforms.length > 0 ? platforms : null,
      query: query || null,
      location: location || null,
    }),
  });
  if (!resp.ok) {
    throw new Error(`API error ${resp.status}`);
  }
  return (await resp.json()) as ScrapeTriggerReport;
}
