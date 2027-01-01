import { type JSX, useEffect, useState } from "react";
import {
  offerPrice,
  openPlanLink,
  planName,
  refreshPlan,
  restorePlan,
  upgradePlan,
  type PlanLink,
  type PlanView as Plan,
} from "./api";
import { usePlan } from "./usePlan";

const legalLinks: [PlanLink, string][] = [
  ["terms", "Terms"],
  ["privacy", "Privacy"],
  ["eula", "EULA"],
  ["delete-account", "Delete account"],
  ["product", "Product"],
];

const buttonClass =
  "rounded-md bg-slate-800/70 px-3 py-1.5 text-xs font-semibold text-slate-200 hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-50";

const PlanView = (): JSX.Element => {
  const { view, loading, apply } = usePlan();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    refreshPlan().then(apply).catch(() => undefined);
  }, [apply]);

  const run = async (action: () => Promise<Plan>): Promise<void> => {
    setBusy(true);
    setError("");
    try {
      apply(await action());
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  const open = (link: PlanLink): void => {
    openPlanLink(link).catch((failure: unknown) => setError(String(failure)));
  };

  const free = view?.plan === "free";
  const web = view?.channel === "web" || view?.channel === "msstore";

  return (
    <div className="mx-auto w-full max-w-md rounded-lg border border-slate-800/60 bg-slate-950/40 p-4">
      <h1 className="text-sm font-semibold uppercase tracking-widest text-slate-400">Plan</h1>
      <div aria-busy={loading} className={loading ? "invisible" : undefined}>
        <p className="mt-2 min-h-[1lh] text-lg font-semibold text-slate-100">{view ? planName(view.plan) : null}</p>
        <div className="mt-4 grid min-h-16 content-start gap-2">
          {free
            ? view.offers.map((offer) => (
                <div key={offer.offerId} className="flex items-center gap-3 text-sm text-slate-200">
                  <span className="flex-1 font-semibold">{planName(offer.plan)}</span>
                  <span>{offerPrice(offer)}</span>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={(): void => {
                      void run(() => upgradePlan(offer.offerId));
                    }}
                    className="rounded-md bg-cyan-500/15 px-3 py-1.5 text-xs font-semibold text-cyan-200 hover:bg-cyan-500/25 disabled:opacity-50"
                  >
                    Upgrade
                  </button>
                </div>
              ))
            : null}
        </div>
        <div className="mt-4 flex min-h-16 flex-wrap content-start gap-2 sm:min-h-0">
          <button
            type="button"
            disabled={busy}
            className={buttonClass}
            onClick={(): void => {
              void run(restorePlan);
            }}
          >
            Restore purchase
          </button>
          {view && !free ? (
            <button type="button" disabled={busy} className={buttonClass} onClick={(): void => open("manage")}>
              Manage plan
            </button>
          ) : null}
          {view && web && view.subscription ? (
            <button type="button" disabled={busy} className={buttonClass} onClick={(): void => open("cancel")}>
              Cancel subscription
            </button>
          ) : null}
        </div>
        <p
          role={error ? "alert" : undefined}
          aria-live="assertive"
          className="mt-2 min-h-[2lh] text-xs text-red-400"
        >
          {error}
        </p>
        <nav aria-label="Legal" className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs text-slate-500">
          {legalLinks.map(([link, label]) => (
            <button key={link} type="button" className="underline hover:text-slate-300" onClick={(): void => open(link)}>
              {label}
            </button>
          ))}
        </nav>
      </div>
    </div>
  );
};

export default PlanView;
