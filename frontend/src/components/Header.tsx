import { KeyRound, RefreshCw, Sparkles } from "lucide-react";

interface HeaderProps {
  scraping: boolean;
  onTriggerScrape: () => void;
  activeDomainLabel?: string | null;
  onChangeDomain?: () => void;
  onOpenIntegrations?: () => void;
}

export function Header({
  scraping,
  onTriggerScrape,
  activeDomainLabel,
  onChangeDomain,
  onOpenIntegrations,
}: HeaderProps) {
  return (
    <header className="sticky top-0 z-30 border-b border-slate-200/80 bg-white/90 backdrop-blur-md">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-indigo-600 text-white shadow-sm">
            <Sparkles className="h-5 w-5" />
          </div>
          <div>
            <h1 className="text-lg font-bold tracking-tight text-slate-900 sm:text-xl">
              job-seekR
            </h1>
            <p className="text-xs text-slate-500">
              Agrégateur d&apos;offres d&apos;emploi
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 sm:gap-3">
          {activeDomainLabel && (
            <div
              data-testid="active-domain-pill"
              className="inline-flex items-center gap-2 rounded-full border border-indigo-200 bg-indigo-50 px-3 py-1 text-xs font-medium text-indigo-800"
            >
              <span>Domaine : {activeDomainLabel}</span>
              {onChangeDomain && (
                <button
                  type="button"
                  data-testid="change-domain-btn"
                  onClick={onChangeDomain}
                  className="font-semibold text-indigo-600 underline hover:text-indigo-800"
                >
                  Changer
                </button>
              )}
            </div>
          )}

          {onOpenIntegrations && (
            <button
              type="button"
              data-testid="integrations-nav-btn"
              onClick={onOpenIntegrations}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 transition hover:bg-slate-50"
            >
              <KeyRound className="h-3.5 w-3.5 text-indigo-600" />
              Connexions
            </button>
          )}

          <button
            type="button"
            data-testid="refresh-offers-btn"
            onClick={onTriggerScrape}
            disabled={scraping}
            className="inline-flex items-center gap-2 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm transition hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${scraping ? "animate-spin" : ""}`}
            />
            {scraping ? "Actualisation..." : "Actualiser les offres"}
          </button>
        </div>
      </div>
    </header>
  );
}
