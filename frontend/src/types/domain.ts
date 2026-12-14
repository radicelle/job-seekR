export type PlatformSlug =
  | "linkedin"
  | "welcome_to_the_jungle"
  | "hello_work"
  | "apec"
  | "free_work"
  | "france_travail"
  | "cadremploi"
  | "meteojob"
  | "remotive"
  | "arbeitnow"
  | "jobicy"
  | "adzuna"
  | "remote_ok";

export type ContractType =
  | "cdi"
  | "cdd"
  | "freelance"
  | "internship"
  | "apprenticeship";

export type RemotePolicy = "full_remote" | "hybrid" | "on_site" | "unspecified";

export type ExperienceLevel =
  | "junior"
  | "mid"
  | "senior"
  | "lead"
  | "executive"
  | "unspecified";

export type SortBy = "relevance" | "newest" | "salary_desc";

export interface PlatformInfo {
  id: PlatformSlug;
  slug: PlatformSlug;
  display_name: string;
  base_url: string;
  focus_area: string;
}

export interface DomainMetadata {
  platforms: PlatformInfo[];
  contract_types: ContractType[];
  remote_policies: RemotePolicy[];
  experience_levels: ExperienceLevel[];
}

export interface SalaryRange {
  min_eur: number | null;
  max_eur: number | null;
}

export interface Location {
  city: string;
  department: string | null;
  region: string | null;
  country: string;
}

export interface Company {
  name: string;
  logo_url: string | null;
  website: string | null;
  industry: string | null;
}

export interface JobOffer {
  id: string;
  platform: PlatformSlug;
  external_id: string;
  title: string;
  company: Company;
  description: string;
  location: Location;
  contract_type: ContractType;
  remote_policy: RemotePolicy;
  experience_level: ExperienceLevel;
  salary: SalaryRange | null;
  skills: string[];
  url: string;
  published_at: string;
  scraped_at: string;
  search_id?: string | null;
  search_criteria?: SearchCriterion | null;
  expires_at?: string | null;
}

export interface SearchCriterion {
  platforms: PlatformSlug[];
  query: string | null;
  location: string | null;
}

export interface IntegrationStatus {
  provider: string;
  display_name: string;
  auth_type: string;
  connected: boolean;
  client_id_masked: string | null;
  docs_url: string;
  description: string;
}

export interface JobFilter {
  query: string | null;
  platforms: PlatformSlug[];
  contract_types: ContractType[];
  remote_policies: RemotePolicy[];
  experience_levels: ExperienceLevel[];
  min_salary_eur: number | null;
  max_salary_eur: number | null;
  location: string | null;
  skills: string[];
  posted_within_days: number | null;
  sort_by: SortBy;
  page: number;
  page_size: number;
}

export interface FacetBucket {
  key: string;
  count: number;
}

export interface SearchFacets {
  platforms: FacetBucket[];
  contract_types: FacetBucket[];
  remote_policies: FacetBucket[];
  experience_levels: FacetBucket[];
  top_skills: FacetBucket[];
}

export interface JobSearchResponse {
  items: JobOffer[];
  total: number;
  page: number;
  page_size: number;
  facets: SearchFacets;
  elapsed_ms: number;
}

export type ScrapeStatus =
  | "success"
  | "partial"
  | "blocked"
  | "rate_limited"
  | "failed";

export interface PlatformStatus {
  platform: PlatformSlug;
  display_name: string;
  base_url: string;
  focus_area: string;
  job_count: number;
  last_status: ScrapeStatus | null;
  last_scraped_at: string | null;
}

export interface ScrapeRun {
  id: string;
  platform: PlatformSlug;
  status: ScrapeStatus;
  jobs_found: number;
  jobs_upserted: number;
  duration_ms: number;
  error_message: string | null;
  started_at: string;
  finished_at: string;
}

export interface ScrapeTriggerReport {
  search_id?: string | null;
  expires_at?: string | null;
  purged_expired?: number;
  total_found: number;
  total_upserted: number;
  runs: ScrapeRun[];
}

export const DEFAULT_FILTER: JobFilter = {
  query: null,
  platforms: [],
  contract_types: [],
  remote_policies: [],
  experience_levels: [],
  min_salary_eur: null,
  max_salary_eur: null,
  location: null,
  skills: [],
  posted_within_days: null,
  sort_by: "relevance",
  page: 1,
  page_size: 24,
};

export const CONTRACT_LABELS: Record<ContractType, string> = {
  cdi: "CDI",
  cdd: "CDD",
  freelance: "Freelance",
  internship: "Stage",
  apprenticeship: "Alternance",
};

export const REMOTE_LABELS: Record<RemotePolicy, string> = {
  full_remote: "Full Remote",
  hybrid: "Hybride",
  on_site: "Présentiel",
  unspecified: "Non précisé",
};

export const EXPERIENCE_LABELS: Record<ExperienceLevel, string> = {
  junior: "Junior",
  mid: "Confirmé",
  senior: "Senior",
  lead: "Lead / Staff",
  executive: "Directeur / VP",
  unspecified: "Non précisé",
};
