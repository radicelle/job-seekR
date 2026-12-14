import { Building2, Calendar, Euro, MapPin } from "lucide-react";
import {
  CONTRACT_LABELS,
  EXPERIENCE_LABELS,
  REMOTE_LABELS,
  type JobOffer,
  type PlatformSlug,
} from "../types/domain";

const PLATFORM_NAMES: Record<PlatformSlug, string> = {
  linkedin: "LinkedIn",
  welcome_to_the_jungle: "Welcome to the Jungle",
  hello_work: "HelloWork",
  apec: "APEC",
  free_work: "Free-Work",
  france_travail: "France Travail",
  cadremploi: "Cadremploi",
  meteojob: "Meteojob",
  remotive: "Remotive",
  arbeitnow: "Arbeitnow",
  jobicy: "Jobicy",
  adzuna: "Adzuna",
  remote_ok: "RemoteOK",
};

const PLATFORM_COLORS: Record<PlatformSlug, string> = {
  linkedin: "bg-blue-100 text-blue-900 border-blue-300",
  welcome_to_the_jungle: "bg-amber-100 text-amber-800 border-amber-200",
  hello_work: "bg-rose-100 text-rose-800 border-rose-200",
  apec: "bg-sky-100 text-sky-800 border-sky-200",
  free_work: "bg-violet-100 text-violet-800 border-violet-200",
  france_travail: "bg-blue-100 text-blue-800 border-blue-200",
  cadremploi: "bg-emerald-100 text-emerald-800 border-emerald-200",
  meteojob: "bg-cyan-100 text-cyan-800 border-cyan-200",
  remotive: "bg-teal-100 text-teal-800 border-teal-200",
  arbeitnow: "bg-indigo-100 text-indigo-800 border-indigo-200",
  jobicy: "bg-fuchsia-100 text-fuchsia-800 border-fuchsia-200",
  adzuna: "bg-lime-100 text-lime-800 border-lime-200",
  remote_ok: "bg-orange-100 text-orange-800 border-orange-200",
};

export function formatSalary(job: JobOffer): string | null {
  if (!job.salary) return null;
  const { min_eur, max_eur } = job.salary;
  const fmt = (n: number) => `${n.toLocaleString("fr-FR")} €`;
  if (min_eur && max_eur) return `${fmt(min_eur)} – ${fmt(max_eur)}`;
  if (min_eur) return `Dès ${fmt(min_eur)}`;
  if (max_eur) return `Jusqu'à ${fmt(max_eur)}`;
  return null;
}

interface JobCardProps {
  job: JobOffer;
  onSelect: (job: JobOffer) => void;
}

export function JobCard({ job, onSelect }: JobCardProps) {
  const salaryText = formatSalary(job);

  return (
    <article
      data-testid="job-card"
      onClick={() => onSelect(job)}
      className="group cursor-pointer rounded-2xl border border-slate-200 bg-white p-5 shadow-xs transition hover:-translate-y-0.5 hover:border-indigo-300 hover:shadow-md"
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="space-y-1">
          <span
            className={`inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-semibold ${
              PLATFORM_COLORS[job.platform]
            }`}
          >
            {PLATFORM_NAMES[job.platform]}
          </span>
          <h3 className="text-base font-bold text-slate-900 group-hover:text-indigo-600">
            {job.title}
          </h3>
        </div>

        {salaryText && (
          <span className="inline-flex items-center gap-1 rounded-xl bg-emerald-50 px-2.5 py-1 text-xs font-semibold text-emerald-700">
            <Euro className="h-3.5 w-3.5" />
            {salaryText}
          </span>
        )}
      </div>

      <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-600">
        <span className="inline-flex items-center gap-1 font-medium text-slate-800">
          <Building2 className="h-3.5 w-3.5 text-slate-400" />
          {job.company.name}
        </span>
        <span className="inline-flex items-center gap-1">
          <MapPin className="h-3.5 w-3.5 text-slate-400" />
          {job.location.city}
          {job.location.department ? ` (${job.location.department})` : ""}
        </span>
        <span className="inline-flex items-center gap-1">
          <Calendar className="h-3.5 w-3.5 text-slate-400" />
          {new Date(job.published_at).toLocaleDateString("fr-FR")}
        </span>
      </div>

      <p className="mt-3 line-clamp-2 text-sm text-slate-600">
        {job.description}
      </p>

      <div className="mt-4 flex flex-wrap items-center gap-1.5">
        <span className="rounded-md bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
          {CONTRACT_LABELS[job.contract_type]}
        </span>
        <span className="rounded-md bg-indigo-50 px-2 py-0.5 text-xs font-medium text-indigo-700">
          {REMOTE_LABELS[job.remote_policy]}
        </span>
        {job.experience_level !== "unspecified" && (
          <span className="rounded-md bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600">
            {EXPERIENCE_LABELS[job.experience_level]}
          </span>
        )}
        {job.skills.slice(0, 4).map((skill) => (
          <span
            key={skill}
            className="rounded-md border border-slate-200 bg-white px-2 py-0.5 text-xs text-slate-600"
          >
            {skill}
          </span>
        ))}
      </div>
    </article>
  );
}
