import { invokeCommand } from "../../lib/tauriInvoke";

export type Entitlement =
  | "duplicates"
  | "snapshots.compare"
  | "scans.scheduled"
  | "reports.export"
  | "cleanup.rules";

export interface Offer {
  offerId: string;
  plan: string;
  kind: "subscription" | "one_time";
  interval: "month" | "year" | null;
  price: { amountMinor: number; currency: string };
}

export interface PlanView {
  plan: string;
  entitlements: string[];
  channel: "web" | "google-play" | "steam" | "msstore";
  subscription: boolean;
  offers: Offer[];
}

export type PlanLink =
  | "manage"
  | "cancel"
  | "terms"
  | "privacy"
  | "eula"
  | "delete-account"
  | "product";

export const readPlan = (): Promise<PlanView> => invokeCommand<PlanView>("plan_state");
export const refreshPlan = (): Promise<PlanView> => invokeCommand<PlanView>("plan_refresh");
export const upgradePlan = (offerId: string): Promise<PlanView> =>
  invokeCommand<PlanView>("plan_upgrade", { offerId });
export const restorePlan = (): Promise<PlanView> => invokeCommand<PlanView>("plan_restore");
export const openPlanLink = (link: PlanLink): Promise<void> =>
  invokeCommand<void>("plan_open", { link });

export const planName = (plan: string): string => plan.charAt(0).toUpperCase() + plan.slice(1);

export const offerPrice = (offer: Offer): string => {
  const amount = new Intl.NumberFormat(undefined, {
    style: "currency",
    currency: offer.price.currency,
  }).format(offer.price.amountMinor / 100);
  return offer.interval ? `${amount} / ${offer.interval}` : amount;
};
