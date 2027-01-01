import type { JSX } from "react";
import { cn } from "../lib/utils";

interface StableTextProps<T extends string> {
  value: T;
  options: readonly T[];
}

export const StableText = <T extends string>({
  value,
  options,
}: StableTextProps<T>): JSX.Element => (
  <span className="inline-grid">
    {options.map((option) => (
      <span
        key={option}
        className={cn("[grid-area:1/1]", option !== value && "invisible")}
      >
        {option}
      </span>
    ))}
  </span>
);
