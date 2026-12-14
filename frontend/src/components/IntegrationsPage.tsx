import { useEffect, useState } from "react";
import {
  ArrowLeft,
  CheckCircle2,
  ExternalLink,
  KeyRound,
  Lock,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import {
  connectIntegration,
  disconnectIntegration,
  fetchIntegrations,
} from "../services/api";
import type { IntegrationStatus } from "../types/domain";

interface IntegrationsPageProps {
  onBack: () => void;
}

export function IntegrationsPage({ onBack }: IntegrationsPageProps) {
  const [items, setItems] = useState<IntegrationStatus[]>([]);
  const [loading, setLoading] = useState(true);
  const [savingProvider, setSavingProvider] = useState<string | null>(null);
  const [forms, setForms] = useState<
    Record<string, { clientId: string; clientSecret: string }>
  >({});
  const [feedback, setFeedback] = useState<{
    type: "ok" | "err";
    text: string;
  } | null>(null);

  const refresh = async () => {
    setLoading(true);
    try {
      const data = await fetchIntegrations();
      setItems(data);
    } catch {
      setFeedback({
        type: "err",
        text: "Impossible de charger les connexions officielles.",
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void refresh();
  }, []);

  const handleConnect = async (provider: string) => {
    const f = forms[provider] ?? { clientId: "", clientSecret: "" };
    if (!f.clientId.trim() || !f.clientSecret.trim()) {
      setFeedback({
        type: "err",
        text: "Veuillez saisir votre identifiant et votre clé secrète.",
      });
      return;
    }
    setSavingProvider(provider);
    setFeedback(null);
    try {
      const updated = await connectIntegration(
        provider,
        f.clientId.trim(),
        f.clientSecret.trim()
      );
      setItems((prev) =>
        prev.map((item) => (item.provider === provider ? updated : item))
      );
      setForms((prev) => ({
        ...prev,
        [provider]: { clientId: "", clientSecret: "" },
      }));
      setFeedback({
        type: "ok",
        text: `${updated.display_name} connecté et chiffré côté serveur.`,
      });
    } catch (err) {
      setFeedback({
        type: "err",
        text:
          err instanceof Error
            ? err.message
            : "Identifiants refusés par le fournisseur.",
      });
    } finally {
      setSavingProvider(null);
    }
  };

  const handleDisconnect = async (provider: string) => {
    setSavingProvider(provider);
    setFeedback(null);
    try {
      await disconnectIntegration(provider);
      setItems((prev) =>
        prev.map((item) =>
          item.provider === provider
            ? { ...item, connected: false, client_id_masked: null }
            : item
        )
      );
      setFeedback({ type: "ok", text: "Connexion supprimée." });
    } catch {
      setFeedback({
        type: "err",
        text: "Impossible de supprimer cette connexion.",
      });
    } finally {
      setSavingProvider(null);
    }
  };

  return (
    <div
      data-testid="integrations-page"
      className="min-h-screen bg-slate-50 px-4 py-8 text-slate-900 sm:px-6"
    >
      <div className="mx-auto max-w-4xl space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <button
            type="button"
            data-testid="integrations-back-btn"
            onClick={onBack}
            className="inline-flex items-center gap-2 rounded-xl border border-slate-200 bg-white px-4 py-2 text-sm font-semibold text-slate-700 shadow-xs transition hover:bg-slate-100"
          >
            <ArrowLeft className="h-4 w-4" />
            Retour aux offres
          </button>

          <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-200 bg-emerald-50 px-3 py-1 text-xs font-medium text-emerald-800">
            <ShieldCheck className="h-4 w-4" />
            Chiffrement AES-256-GCM • Aucun secret stocké dans le navigateur
          </span>
        </div>

        <div className="rounded-3xl border border-slate-200 bg-white p-6 shadow-sm sm:p-8">
          <div className="flex items-start gap-3">
            <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-indigo-600 text-white">
              <KeyRound className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-xl font-bold text-slate-900">
                Connexions officielles (OAuth2 &amp; API)
              </h1>
              <p className="mt-1 text-sm text-slate-500">
                Connectez vos identifiants développeur gratuits en 30 secondes.
                Ils sont vérifiés en direct, chiffrés côté serveur et ne sont
                jamais renvoyés au navigateur.
              </p>
            </div>
          </div>

          {feedback && (
            <div
              data-testid="integration-feedback"
              className={`mt-5 rounded-xl border px-4 py-3 text-sm font-medium ${
                feedback.type === "ok"
                  ? "border-emerald-200 bg-emerald-50 text-emerald-800"
                  : "border-rose-200 bg-rose-50 text-rose-800"
              }`}
            >
              {feedback.text}
            </div>
          )}

          <div className="mt-6 grid gap-5">
            {loading ? (
              <div className="h-40 animate-pulse rounded-2xl bg-slate-100" />
            ) : (
              items.map((item) => {
                const f = forms[item.provider] ?? {
                  clientId: "",
                  clientSecret: "",
                };
                const busy = savingProvider === item.provider;
                return (
                  <section
                    key={item.provider}
                    data-testid={`integration-card-${item.provider}`}
                    className="rounded-2xl border border-slate-200 p-5"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-3">
                      <div>
                        <div className="flex items-center gap-2">
                          <h2 className="text-base font-bold text-slate-900">
                            {item.display_name}
                          </h2>
                          {item.connected ? (
                            <span
                              data-testid={`integration-status-${item.provider}`}
                              className="inline-flex items-center gap-1 rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-semibold text-emerald-800"
                            >
                              <CheckCircle2 className="h-3.5 w-3.5" />
                              Connecté ({item.client_id_masked})
                            </span>
                          ) : (
                            <span
                              data-testid={`integration-status-${item.provider}`}
                              className="inline-flex items-center gap-1 rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-600"
                            >
                              Non connecté
                            </span>
                          )}
                        </div>
                        <p className="mt-1 text-sm text-slate-500">
                          {item.description}
                        </p>
                      </div>

                      <a
                        href={item.docs_url}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:underline"
                      >
                        Obtenir mes identifiants
                        <ExternalLink className="h-3.5 w-3.5" />
                      </a>
                    </div>

                    <form
                      onSubmit={(e) => {
                        e.preventDefault();
                        void handleConnect(item.provider);
                      }}
                      className="mt-4 grid gap-3 sm:grid-cols-2"
                    >
                      <input
                        type="text"
                        autoComplete="off"
                        data-testid={`integration-id-${item.provider}`}
                        placeholder={
                          item.provider === "france_travail"
                            ? "Client ID (ex: PAR_...)"
                            : item.provider === "linkedin"
                              ? "Client ID LinkedIn"
                              : "App ID"
                        }
                        value={f.clientId}
                        onChange={(e) =>
                          setForms((prev) => ({
                            ...prev,
                            [item.provider]: {
                              ...f,
                              clientId: e.target.value,
                            },
                          }))
                        }
                        className="rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:bg-white focus:outline-none"
                      />
                      <input
                        type="password"
                        autoComplete="off"
                        data-testid={`integration-secret-${item.provider}`}
                        placeholder={
                          item.provider === "france_travail"
                            ? "Client Secret"
                            : item.provider === "linkedin"
                              ? "Client Secret LinkedIn"
                              : "App Key"
                        }
                        value={f.clientSecret}
                        onChange={(e) =>
                          setForms((prev) => ({
                            ...prev,
                            [item.provider]: {
                              ...f,
                              clientSecret: e.target.value,
                            },
                          }))
                        }
                        className="rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:bg-white focus:outline-none"
                      />

                      <div className="flex flex-wrap items-center gap-2 sm:col-span-2">
                        <button
                          type="submit"
                          disabled={busy}
                          data-testid={`integration-submit-${item.provider}`}
                          className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-xs transition hover:bg-indigo-700 disabled:opacity-60"
                        >
                          <Lock className="h-3.5 w-3.5" />
                          {busy ? "Vérification..." : "Tester & Connecter"}
                        </button>

                        {item.connected && (
                          <button
                            type="button"
                            disabled={busy}
                            data-testid={`integration-disconnect-${item.provider}`}
                            onClick={() => void handleDisconnect(item.provider)}
                            className="inline-flex items-center gap-1.5 rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2 text-xs font-semibold text-rose-700 transition hover:bg-rose-100 disabled:opacity-60"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                            Déconnecter
                          </button>
                        )}
                      </div>
                    </form>
                  </section>
                );
              })
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
