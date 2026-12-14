import type { PlatformStatus } from "../types/domain";

interface PlatformStatusBarProps {
  platforms: PlatformStatus[];
}

export function PlatformStatusBar({ platforms }: PlatformStatusBarProps) {
  if (platforms.length === 0) return null;

  return (
    <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200 bg-white px-4 py-2.5 shadow-xs">
      <span className="text-xs font-semibold text-slate-500">
        Sources actives :
      </span>
      {platforms.map((p) => (
        <span
          key={p.platform}
          title={p.focus_area}
          className="inline-flex items-center gap-1.5 rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-700"
        >
          <span
            className={`h-1.5 w-1.5 rounded-full ${
              p.last_status === "success"
                ? "bg-emerald-500"
                : p.last_status === "blocked" || p.last_status === "rate_limited"
                  ? "bg-amber-500"
                  : "bg-slate-400"
            }`}
          />
          {p.display_name}
        </span>
      ))}
    </div>
  );
}
