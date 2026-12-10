import clsx from "clsx";

/**
 * `underline` : onglets de page (projet). `segmented` : bascule de vue compacte (jour/semaine,
 * calendrier/frise), a placer dans une barre d'outils.
 */
export function Tabs<T extends string>({ items, value, onChange, label, variant = "underline" }: {
  items: { id: T; label: string }[];
  value: T;
  onChange: (id: T) => void;
  label?: string;
  variant?: "underline" | "segmented";
}) {
  const segmented = variant === "segmented";
  return (
    <div
      role="tablist"
      aria-label={label}
      className={segmented ? "inline-flex h-8 items-center gap-0.5 rounded-lg bg-hover p-0.5" : "flex gap-1 border-b border-line"}
    >
      {items.map((it) => {
        const on = it.id === value;
        return (
          <button
            key={it.id}
            role="tab"
            type="button"
            aria-selected={on}
            onClick={() => onChange(it.id)}
            className={clsx(
              "text-sm font-medium transition-colors",
              segmented
                ? ["h-7 rounded-md px-3", on ? "bg-surface text-ink shadow-[0_0_0_1px_var(--line)]" : "text-ink-2 hover:text-ink"]
                : ["-mb-px border-b-2 px-3 py-2", on ? "border-accent text-ink" : "border-transparent text-ink-2 hover:text-ink"],
            )}
          >
            {it.label}
          </button>
        );
      })}
    </div>
  );
}
