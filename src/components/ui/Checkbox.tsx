import type { InputHTMLAttributes } from "react";

export function Checkbox({ label, ...rest }: Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { label: string }) {
  return (
    <label className="inline-flex cursor-pointer items-center gap-2 text-sm">
      <input type="checkbox" className="size-4 rounded border-line-strong accent-accent" {...rest} />
      <span>{label}</span>
    </label>
  );
}
