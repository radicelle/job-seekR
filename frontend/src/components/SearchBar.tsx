import { MapPin, Search, SlidersHorizontal } from "lucide-react";
import type { SortBy } from "../types/domain";

interface SearchBarProps {
  query: string;
  location: string;
  sortBy: SortBy;
  total: number;
  searching: boolean;
  onQueryChange: (value: string) => void;
  onLocationChange: (value: string) => void;
  onSortChange: (value: SortBy) => void;
  onSearchSubmit: () => void;
  onToggleMobileFilters: () => void;
}

export function SearchBar({
  query,
  location,
  sortBy,
  total,
  searching,
  onQueryChange,
  onLocationChange,
  onSortChange,
  onSearchSubmit,
  onToggleMobileFilters,
}: SearchBarProps) {
  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    onSearchSubmit();
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="rounded-2xl border border-slate-200 bg-white p-3 shadow-sm sm:p-4"
    >
      <div className="flex flex-col gap-3 md:flex-row md:items-center">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
          <input
            type="search"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            placeholder="Poste, compétence, entreprise (ex: Développeur, Product Manager)..."
            className="w-full rounded-xl border border-slate-200 bg-slate-50 py-2.5 pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:bg-white focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
          />
        </div>

        <div className="relative md:w-56">
          <MapPin className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
          <input
            type="text"
            value={location}
            onChange={(e) => onLocationChange(e.target.value)}
            placeholder="Villes ou zones (ex: Paris, Lyon, IDF, Bretagne...)"
            className="w-full rounded-xl border border-slate-200 bg-slate-50 py-2.5 pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:bg-white focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 md:justify-end">
          <button
            type="button"
            onClick={onToggleMobileFilters}
            className="inline-flex items-center gap-1.5 rounded-xl border border-slate-200 bg-white px-3 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 lg:hidden"
          >
            <SlidersHorizontal className="h-4 w-4" />
            Filtres
          </button>

          <select
            aria-label="Trier les offres"
            value={sortBy}
            onChange={(e) => onSortChange(e.target.value as SortBy)}
            className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-2.5 text-sm font-medium text-slate-700 focus:border-indigo-500 focus:bg-white focus:outline-none"
          >
            <option value="relevance">Pertinence</option>
            <option value="newest">Plus récentes</option>
            <option value="salary_desc">Salaire décroissant</option>
          </select>

          <button
            type="submit"
            data-testid="search-submit-btn"
            disabled={searching}
            className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
          >
            <Search className="h-4 w-4" />
            {searching ? "Recherche..." : "Rechercher"}
          </button>

          <span className="hidden text-xs font-medium text-slate-500 sm:inline-block">
            {total} offre{total > 1 ? "s" : ""}
          </span>
        </div>
      </div>
    </form>
  );
}
