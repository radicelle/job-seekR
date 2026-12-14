import { ChevronLeft, ChevronRight, SearchX } from "lucide-react";
import type { JobOffer } from "../types/domain";
import { JobCard } from "./JobCard";

interface JobListProps {
  jobs: JobOffer[];
  loading: boolean;
  page: number;
  pageSize: number;
  total: number;
  onPageChange: (nextPage: number) => void;
  onSelectJob: (job: JobOffer) => void;
  onResetFilters: () => void;
}

export function JobList({
  jobs,
  loading,
  page,
  pageSize,
  total,
  onPageChange,
  onSelectJob,
  onResetFilters,
}: JobListProps) {
  if (loading) {
    return (
      <div className="grid gap-4">
        {[1, 2, 3].map((i) => (
          <div
            key={i}
            className="h-40 animate-pulse rounded-2xl border border-slate-200 bg-white p-5"
          />
        ))}
      </div>
    );
  }

  if (jobs.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-slate-300 bg-white px-6 py-14 text-center">
        <SearchX className="h-10 w-10 text-slate-400" />
        <h3 className="mt-3 text-base font-semibold text-slate-900">
          Aucune offre ne correspond à ces critères
        </h3>
        <p className="mt-1 text-sm text-slate-500">
          Essayez d&apos;élargir vos filtres ou de réinitialiser la recherche.
        </p>
        <button
          type="button"
          onClick={onResetFilters}
          className="mt-4 rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700"
        >
          Réinitialiser les filtres
        </button>
      </div>
    );
  }

  const totalPages = Math.max(1, Math.ceil(total / pageSize));

  return (
    <div className="space-y-4">
      <div className="grid gap-4">
        {jobs.map((job) => (
          <JobCard key={job.id} job={job} onSelect={onSelectJob} />
        ))}
      </div>

      {totalPages > 1 && (
        <nav
          aria-label="Pagination"
          data-testid="pagination-bar"
          className="flex items-center justify-between rounded-2xl border border-slate-200 bg-white px-4 py-3 shadow-xs"
        >
          <button
            type="button"
            data-testid="pagination-prev"
            disabled={page <= 1}
            onClick={() => onPageChange(page - 1)}
            className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-3 py-1.5 text-xs font-semibold text-slate-700 transition hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-40"
          >
            <ChevronLeft className="h-4 w-4" />
            Précédent
          </button>

          <span
            data-testid="pagination-info"
            className="text-xs font-medium text-slate-600"
          >
            Page {page} / {totalPages}
          </span>

          <button
            type="button"
            data-testid="pagination-next"
            disabled={page >= totalPages}
            onClick={() => onPageChange(page + 1)}
            className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-3 py-1.5 text-xs font-semibold text-slate-700 transition hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-40"
          >
            Suivant
            <ChevronRight className="h-4 w-4" />
          </button>
        </nav>
      )}
    </div>
  );
}
