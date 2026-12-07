import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { readPlan, type Entitlement, type PlanView } from "./api";

export const PLAN_QUERY_KEY = ["plan"] as const;

export const usePlan = (): {
  view: PlanView | undefined;
  has: (entitlement: Entitlement) => boolean;
  apply: (view: PlanView) => void;
} => {
  const client = useQueryClient();
  const { data } = useQuery({
    queryKey: PLAN_QUERY_KEY,
    queryFn: readPlan,
    refetchOnWindowFocus: true,
  });
  const has = useCallback(
    (entitlement: Entitlement): boolean => Boolean(data?.entitlements.includes(entitlement)),
    [data],
  );
  const apply = useCallback(
    (view: PlanView): void => {
      client.setQueryData(PLAN_QUERY_KEY, view);
    },
    [client],
  );
  return { view: data, has, apply };
};
