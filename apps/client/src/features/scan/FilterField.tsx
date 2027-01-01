import { type JSX, useId } from "react";

interface FilterFieldProps {
  label: string;
  value: string;
  placeholder: string;
  error: string | null;
  onChange: (value: string) => void;
}

export const FilterField = ({
  label,
  value,
  placeholder,
  error,
  onChange,
}: FilterFieldProps): JSX.Element => {
  const errorId = useId();
  return (
    <div>
      <label className="block text-xs text-slate-400">
        {label}
        <input
          type="text"
          value={value}
          onChange={(event): void => onChange(event.target.value)}
          placeholder={placeholder}
          aria-invalid={error !== null}
          aria-describedby={errorId}
          className="mt-1 w-full rounded-md border border-slate-700 bg-slate-950 px-2 py-1.5 text-xs text-slate-200"
        />
      </label>
      <p
        id={errorId}
        aria-live="polite"
        className="min-h-[1lh] text-[10px] text-amber-400"
      >
        {error}
      </p>
    </div>
  );
};
