import { RotateCcw, X } from "lucide-react";
import {
  CONTRACT_LABELS,
  EXPERIENCE_LABELS,
  REMOTE_LABELS,
  type ContractType,
  type DomainMetadata,
  type ExperienceLevel,
  type JobFilter,
  type PlatformSlug,
  type RemotePolicy,
  type SearchFacets,
} from "../types/domain";

interface FilterSidebarProps {
  metadata: DomainMetadata | null;
  filter: JobFilter;
  facets: SearchFacets;
  mobileOpen: boolean;
  onCloseMobile: () => void;
  onChangeFilter: (updater: (prev: JobFilter) => JobFilter) => void;
  onReset: () => void;
}

function toggleItem<T extends string>(list: T[], value: T): T[] {
  return list.includes(value)
    ? list.filter((item) => item !== value)
    : [...list, value];
}

export function FilterSidebar({
  metadata,
  filter,
  facets,
  mobileOpen,
  onCloseMobile,
  onChangeFilter,
  onReset,
}: FilterSidebarProps) {
  const countFor = (buckets: { key: string; count: number }[], key: string) =>
    buckets.find((b) => b.key === key)?.count ?? 0;

  const content = (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-slate-700">
          Filtres
        </h2>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onReset}
            className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium text-indigo-600 hover:bg-indigo-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Réinitialiser
          </button>
          <button
            type="button"
            onClick={onCloseMobile}
            aria-label="Fermer les filtres"
            className="rounded-lg p-1 text-slate-500 hover:bg-slate-100 lg:hidden"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* French Pure-Player Platforms */}
      <div data-testid="platform-filters" className="space-y-2">
        <h3 className="text-xs font-semibold text-slate-500">
          Plateformes
        </h3>
        <div className="space-y-1.5">
          {(metadata?.platforms ?? []).map((p) => {
            const checked = filter.platforms.includes(p.slug);
            const cnt = countFor(facets.platforms, p.slug);
            return (
              <label
                key={p.slug}
                className="flex cursor-pointer items-center justify-between rounded-lg px-2 py-1.5 text-sm transition hover:bg-slate-50"
              >
                <span className="flex items-center gap-2 text-slate-700">
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={() =>
                      onChangeFilter((prev) => ({
                        ...prev,
                        page: 1,
                        platforms: toggleItem<PlatformSlug>(
                          prev.platforms,
                          p.slug
                        ),
                      }))
                    }
                    className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                  />
                  {p.display_name}
                </span>
                <span className="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600">
                  {cnt}
                </span>
              </label>
            );
          })}
        </div>
      </div>

      {/* Contract Types */}
      <div className="space-y-2">
        <h3 className="text-xs font-semibold text-slate-500">Type de contrat</h3>
        <div className="space-y-1.5">
          {(metadata?.contract_types ?? []).map((ct) => {
            const checked = filter.contract_types.includes(ct);
            return (
              <label
                key={ct}
                className="flex cursor-pointer items-center justify-between rounded-lg px-2 py-1 text-sm text-slate-700 hover:bg-slate-50"
              >
                <span className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={() =>
                      onChangeFilter((prev) => ({
                        ...prev,
                        page: 1,
                        contract_types: toggleItem<ContractType>(
                          prev.contract_types,
                          ct
                        ),
                      }))
                    }
                    className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                  />
                  {CONTRACT_LABELS[ct]}
                </span>
                <span className="text-xs text-slate-400">
                  {countFor(facets.contract_types, ct)}
                </span>
              </label>
            );
          })}
        </div>
      </div>

      {/* Remote Policy */}
      <div className="space-y-2">
        <h3 className="text-xs font-semibold text-slate-500">Télétravail</h3>
        <div className="space-y-1.5">
          {(metadata?.remote_policies ?? [])
            .filter((r) => r !== "unspecified")
            .map((rp) => {
              const checked = filter.remote_policies.includes(rp);
              return (
                <label
                  key={rp}
                  className="flex cursor-pointer items-center justify-between rounded-lg px-2 py-1 text-sm text-slate-700 hover:bg-slate-50"
                >
                  <span className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        onChangeFilter((prev) => ({
                          ...prev,
                          page: 1,
                          remote_policies: toggleItem<RemotePolicy>(
                            prev.remote_policies,
                            rp
                          ),
                        }))
                      }
                      className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                    />
                    {REMOTE_LABELS[rp]}
                  </span>
                  <span className="text-xs text-slate-400">
                    {countFor(facets.remote_policies, rp)}
                  </span>
                </label>
              );
            })}
        </div>
      </div>

      {/* Experience Level */}
      <div className="space-y-2">
        <h3 className="text-xs font-semibold text-slate-500">Expérience</h3>
        <div className="flex flex-wrap gap-1.5">
          {(metadata?.experience_levels ?? [])
            .filter((lvl) => lvl !== "unspecified")
            .map((lvl) => {
              const active = filter.experience_levels.includes(lvl);
              return (
                <button
                  key={lvl}
                  type="button"
                  onClick={() =>
                    onChangeFilter((prev) => ({
                      ...prev,
                      page: 1,
                      experience_levels: toggleItem<ExperienceLevel>(
                        prev.experience_levels,
                        lvl
                      ),
                    }))
                  }
                  className={`rounded-full px-2.5 py-1 text-xs font-medium transition ${
                    active
                      ? "bg-indigo-600 text-white"
                      : "bg-slate-100 text-slate-700 hover:bg-slate-200"
                  }`}
                >
                  {EXPERIENCE_LABELS[lvl]}
                </button>
              );
            })}
        </div>
      </div>

      {/* Minimum Salary */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-semibold text-slate-500">
            Salaire min. annuel
          </h3>
          <span className="text-xs font-semibold text-indigo-600">
            {filter.min_salary_eur
              ? `${Math.round(filter.min_salary_eur / 1000)} k€+`
              : "Tous"}
          </span>
        </div>
        <input
          type="range"
          aria-label="Salaire minimum annuel"
          data-testid="salary-slider"
          min={0}
          max={120000}
          step={5000}
          value={filter.min_salary_eur ?? 0}
          onChange={(e) => {
            const val = Number(e.target.value);
            onChangeFilter((prev) => ({
              ...prev,
              page: 1,
              min_salary_eur: val > 0 ? val : null,
            }));
          }}
          className="w-full accent-indigo-600"
        />
      </div>
    </div>
  );

  return (
    <>
      <aside className="hidden w-72 shrink-0 rounded-2xl border border-slate-200 bg-white p-5 shadow-sm lg:block">
        {content}
      </aside>

      {mobileOpen && (
        <div className="fixed inset-0 z-40 flex lg:hidden">
          <div
            className="fixed inset-0 bg-slate-900/40 backdrop-blur-xs"
            onClick={onCloseMobile}
          />
          <aside className="relative z-50 h-full w-80 max-w-full overflow-y-auto bg-white p-5 shadow-xl">
            {content}
          </aside>
        </div>
      )}
    </>
  );
}
