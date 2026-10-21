import clsx from "clsx";
import { useId } from "react";
import type { InputHTMLAttributes, ReactNode, SelectHTMLAttributes, TextareaHTMLAttributes } from "react";

export const fieldClass =
  "w-full rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-sm text-zinc-900 placeholder:text-zinc-400 " +
  "focus-visible:outline-indigo-500 disabled:opacity-60 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100";

function Field({ label, id, children }: { label?: string; id: string; children: ReactNode }) {
  if (!label) return <>{children}</>;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-xs font-medium text-zinc-600 dark:text-zinc-400">
        {label}
      </label>
      {children}
    </div>
  );
}

export function Input({ label, className, ...rest }: InputHTMLAttributes<HTMLInputElement> & { label?: string }) {
  const id = useId();
  return (
    <Field label={label} id={id}>
      <input id={id} className={clsx(fieldClass, className)} {...rest} />
    </Field>
  );
}

export function Textarea({ label, className, ...rest }: TextareaHTMLAttributes<HTMLTextAreaElement> & { label?: string }) {
  const id = useId();
  return (
    <Field label={label} id={id}>
      <textarea id={id} className={clsx(fieldClass, "min-h-20 resize-y", className)} {...rest} />
    </Field>
  );
}

export function Select({ label, className, children, ...rest }: SelectHTMLAttributes<HTMLSelectElement> & { label?: string }) {
  const id = useId();
  return (
    <Field label={label} id={id}>
      <select id={id} className={clsx(fieldClass, className)} {...rest}>
        {children}
      </select>
    </Field>
  );
}
