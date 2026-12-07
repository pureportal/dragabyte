import { useNavigate } from "@tanstack/react-router";
import type { JSX } from "react";

export const UpgradeButton = ({ className }: { className?: string }): JSX.Element => {
  const navigate = useNavigate();
  return (
    <button
      type="button"
      onClick={(): void => {
        void navigate({ to: "/plan" });
      }}
      className={
        className ??
        "rounded-md bg-cyan-500/15 px-3 py-1.5 text-xs font-semibold text-cyan-200 hover:bg-cyan-500/25"
      }
    >
      Upgrade
    </button>
  );
};
