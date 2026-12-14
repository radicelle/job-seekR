import { Building2, ExternalLink, MapPin, X } from "lucide-react";
import {
  CONTRACT_LABELS,
  EXPERIENCE_LABELS,
  REMOTE_LABELS,
  type JobOffer,
} from "../types/domain";
import { formatSalary } from "./JobCard";

interface JobDetailDrawerProps {
  job: JobOffer | null;
  onClose: () => void;
}

export function JobDetailDrawer({ job, onClose }: JobDetailDrawerProps) {
  if (!job) return null;
  const salaryText = formatSalary(job);

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      <div
        className="fixed inset-0 bg-slate-900/40 backdrop-blur-xs"
        onClick={onClose}
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={job.title}
        className="relative z-10 flex h-full w-full max-w-xl flex-col overflow-y-auto bg-white p-6 shadow-2xl"
      >
        <div className="flex items-start justify-between gap-4 border-b border-slate-100 pb-4">
          <div>
            <h2 className="text-xl font-bold text-slate-900">{job.title}</h2>
            <div className="mt-1 flex flex-wrap items-center gap-3 text-sm text-slate-600">
              <span className="inline-flex items-center gap-1 font-medium text-slate-800">
                <Building2 className="h-4 w-4 text-slate-400" />
                {job.company.name}
              </span>
              <span className="inline-flex items-center gap-1">
                <MapPin className="h-4 w-4 text-slate-400" />
                {job.location.city}, {job.location.country}
              </span>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer le détail"
            className="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <div className="mt-5 flex flex-wrap gap-2">
          <span className="rounded-lg bg-slate-100 px-3 py-1 text-xs font-semibold text-slate-700">
            {CONTRACT_LABELS[job.contract_type]}
          </span>
          <span className="rounded-lg bg-indigo-50 px-3 py-1 text-xs font-semibold text-indigo-700">
            {REMOTE_LABELS[job.remote_policy]}
          </span>
          <span className="rounded-lg bg-slate-100 px-3 py-1 text-xs font-semibold text-slate-700">
            {EXPERIENCE_LABELS[job.experience_level]}
          </span>
          {salaryText && (
            <span className="rounded-lg bg-emerald-50 px-3 py-1 text-xs font-semibold text-emerald-700">
              {salaryText}
            </span>
          )}
        </div>

        <div className="mt-6 space-y-2">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
            Description du poste
          </h3>
          <p className="whitespace-pre-line text-sm leading-relaxed text-slate-700">
            {job.description}
          </p>
        </div>

        {job.skills.length > 0 && (
          <div className="mt-6 space-y-2">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              Compétences détectées
            </h3>
            <div className="flex flex-wrap gap-1.5">
              {job.skills.map((skill) => (
                <span
                  key={skill}
                  className="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs font-medium text-slate-700"
                >
                  {skill}
                </span>
              ))}
            </div>
          </div>
        )}

        <div className="mt-auto pt-8">
          <a
            href={job.url}
            target="_blank"
            rel="noreferrer"
            className="inline-flex w-full items-center justify-center gap-2 rounded-xl bg-indigo-600 px-4 py-3 text-sm font-semibold text-white shadow-sm transition hover:bg-indigo-700"
          >
            Postuler sur la plateforme
            <ExternalLink className="h-4 w-4" />
          </a>
        </div>
      </div>
    </div>
  );
}
