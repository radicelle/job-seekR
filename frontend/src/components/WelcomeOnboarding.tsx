import { useState } from "react";
import {
  Briefcase,
  Cloud,
  Code2,
  Cpu,
  MapPin,
  Palette,
  Rocket,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import type { PlatformSlug } from "../types/domain";

export const DOMAIN_FOCUS_STORAGE_KEY = "jobseekr_domain_focus";

export interface DomainFocusPreference {
  domainId: string;
  label: string;
  query: string;
  location: string;
  platforms: PlatformSlug[];
}

interface DomainPreset {
  id: string;
  label: string;
  description: string;
  query: string;
  icon: typeof Code2;
}

const DOMAIN_PRESETS: DomainPreset[] = [
  {
    id: "dev",
    label: "Développement & Software",
    description: "Backend, Frontend, Fullstack, Mobile, Rust, TypeScript, Java",
    query: "développeur",
    icon: Code2,
  },
  {
    id: "data_ai",
    label: "Data, IA & Machine Learning",
    description: "Data Engineer, Data Scientist, ML Engineer, Analytics",
    query: "data engineer",
    icon: Cpu,
  },
  {
    id: "cloud_devops",
    label: "Cloud, DevOps & Cybersécurité",
    description: "SRE, Kubernetes, AWS/GCP, Terraform, SecOps",
    query: "devops",
    icon: Cloud,
  },
  {
    id: "product_design",
    label: "Produit & Design",
    description: "Product Manager, Product Owner, UX/UI Designer",
    query: "product manager",
    icon: Palette,
  },
  {
    id: "finance_mgmt",
    label: "Finance, Conseil & Direction",
    description: "Finance, Audit, Stratégie, Management, C-Level",
    query: "finance",
    icon: Briefcase,
  },
  {
    id: "custom",
    label: "Domaine personnalisé",
    description: "Saisissez exactement votre métier ou mot-clé cible",
    query: "",
    icon: SlidersHorizontal,
  },
];

const ALL_PLATFORMS: { slug: PlatformSlug; name: string }[] = [
  { slug: "linkedin", name: "LinkedIn" },
  { slug: "free_work", name: "Free-Work" },
  { slug: "hello_work", name: "HelloWork" },
  { slug: "meteojob", name: "Meteojob" },
  { slug: "welcome_to_the_jungle", name: "Welcome to the Jungle" },
  { slug: "apec", name: "APEC" },
  { slug: "france_travail", name: "France Travail" },
  { slug: "cadremploi", name: "Cadremploi" },
  { slug: "remotive", name: "Remotive" },
  { slug: "arbeitnow", name: "Arbeitnow" },
  { slug: "jobicy", name: "Jobicy" },
  { slug: "remote_ok", name: "RemoteOK" },
  { slug: "adzuna", name: "Adzuna" },
];

const DEFAULT_SELECTED_PLATFORMS: PlatformSlug[] = [
  "linkedin",
  "free_work",
  "hello_work",
  "meteojob",
  "france_travail",
  "remotive",
  "arbeitnow",
  "jobicy",
  "remote_ok",
];

interface WelcomeOnboardingProps {
  scraping: boolean;
  onComplete: (preference: DomainFocusPreference) => void;
}

export function WelcomeOnboarding({
  scraping,
  onComplete,
}: WelcomeOnboardingProps) {
  const [selectedId, setSelectedId] = useState<string>("dev");
  const [customQuery, setCustomQuery] = useState<string>("");
  const [location, setLocation] = useState<string>("France");
  const [selectedPlatforms, setSelectedPlatforms] = useState<PlatformSlug[]>(
    DEFAULT_SELECTED_PLATFORMS
  );

  const selectedPreset =
    DOMAIN_PRESETS.find((p) => p.id === selectedId) ?? DOMAIN_PRESETS[0];
  const effectiveQuery =
    selectedId === "custom" ? customQuery.trim() : selectedPreset.query;
  const canSubmit =
    !scraping && effectiveQuery.length > 0 && selectedPlatforms.length > 0;

  const togglePlatform = (slug: PlatformSlug) => {
    setSelectedPlatforms((prev) =>
      prev.includes(slug) ? prev.filter((p) => p !== slug) : [...prev, slug]
    );
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSubmit) return;

    onComplete({
      domainId: selectedPreset.id,
      label:
        selectedId === "custom"
          ? effectiveQuery
          : selectedPreset.label,
      query: effectiveQuery,
      location: location.trim() || "France",
      platforms: selectedPlatforms,
    });
  };

  return (
    <div
      data-testid="welcome-onboarding"
      className="flex min-h-screen items-center justify-center bg-gradient-to-br from-slate-50 via-indigo-50/40 to-slate-100 px-4 py-10"
    >
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-4xl rounded-3xl border border-slate-200/80 bg-white p-6 shadow-xl sm:p-10"
      >
        <div className="mb-8 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div className="flex items-center gap-3">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-indigo-600 text-white shadow-md">
              <Sparkles className="h-6 w-6" />
            </div>
            <div>
              <h1 className="text-2xl font-bold tracking-tight text-slate-900">
                Bienvenue sur job-seekR
              </h1>
              <p className="text-sm text-slate-500">
                Choisissez votre domaine pour personnaliser votre recherche et
                n&apos;afficher que des offres pertinentes.
              </p>
            </div>
          </div>
        </div>

        <div className="space-y-6">
          <div>
            <h2 className="mb-3 text-sm font-semibold uppercase tracking-wide text-slate-600">
              1. Choisissez votre domaine principal
            </h2>
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {DOMAIN_PRESETS.map((preset) => {
                const Icon = preset.icon;
                const active = preset.id === selectedId;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    data-testid={`domain-card-${preset.id}`}
                    onClick={() => setSelectedId(preset.id)}
                    className={`flex flex-col items-start gap-2 rounded-2xl border p-4 text-left transition ${
                      active
                        ? "border-indigo-600 bg-indigo-50/70 ring-2 ring-indigo-600/20"
                        : "border-slate-200 bg-white hover:border-indigo-300 hover:bg-slate-50"
                    }`}
                  >
                    <div
                      className={`flex h-9 w-9 items-center justify-center rounded-xl ${
                        active
                          ? "bg-indigo-600 text-white"
                          : "bg-slate-100 text-slate-600"
                      }`}
                    >
                      <Icon className="h-4 w-4" />
                    </div>
                    <div className="font-semibold text-slate-900">
                      {preset.label}
                    </div>
                    <p className="text-xs leading-relaxed text-slate-500">
                      {preset.description}
                    </p>
                  </button>
                );
              })}
            </div>

            {selectedId === "custom" && (
              <div className="mt-3">
                <input
                  type="text"
                  data-testid="custom-domain-input"
                  value={customQuery}
                  onChange={(e) => setCustomQuery(e.target.value)}
                  placeholder="Ex: Rust, Commercial B2B, Infirmière..."
                  className="w-full rounded-xl border border-slate-300 px-4 py-2.5 text-sm text-slate-900 outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
                />
              </div>
            )}
          </div>

          <div className="grid gap-6 sm:grid-cols-2">
            <div>
              <label
                htmlFor="onboarding-location"
                className="mb-2 block text-sm font-semibold uppercase tracking-wide text-slate-600"
              >
                2. Localisation
              </label>
              <div className="relative">
                <MapPin className="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-slate-400" />
                <input
                  id="onboarding-location"
                  type="text"
                  data-testid="onboarding-location-input"
                  value={location}
                  onChange={(e) => setLocation(e.target.value)}
                  placeholder="France, Paris, Lyon..."
                  className="w-full rounded-xl border border-slate-300 py-2.5 pr-4 pl-10 text-sm text-slate-900 outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
                />
              </div>
            </div>

            <div>
              <div className="mb-2 text-sm font-semibold uppercase tracking-wide text-slate-600">
                3. Plateformes ciblées ({selectedPlatforms.length})
              </div>
              <div className="flex flex-wrap gap-2">
                {ALL_PLATFORMS.map((p) => {
                  const checked = selectedPlatforms.includes(p.slug);
                  return (
                    <button
                      key={p.slug}
                      type="button"
                      onClick={() => togglePlatform(p.slug)}
                      className={`rounded-full border px-3 py-1 text-xs font-medium transition ${
                        checked
                          ? "border-indigo-600 bg-indigo-600 text-white"
                          : "border-slate-200 bg-slate-50 text-slate-600 hover:border-slate-300"
                      }`}
                    >
                      {p.name}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          <div className="flex flex-col items-stretch justify-between gap-3 border-t border-slate-100 pt-6 sm:flex-row sm:items-center">
            <p className="text-xs text-slate-500">
              Requête initiale :{" "}
              <span className="font-semibold text-slate-700">
                {effectiveQuery || "—"}
              </span>{" "}
              •{" "}
              <span className="font-semibold text-slate-700">
                {location.trim() || "France"}
              </span>
            </p>
            <button
              type="submit"
              data-testid="start-focused-search"
              disabled={!canSubmit}
              className="inline-flex items-center justify-center gap-2 rounded-xl bg-indigo-600 px-6 py-3 text-sm font-semibold text-white shadow-sm transition hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-50"
            >
              <Rocket className="h-4 w-4" />
              {scraping ? "Recherche en cours..." : "Lancer ma recherche ciblée"}
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}
