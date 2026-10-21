import { Briefcase, BookOpen, Code, Folder, Heart, Home, Inbox, Lightbulb, Rocket, Star, type LucideIcon } from "lucide-react";

export const PROJECT_COLORS = ["#6366f1", "#0ea5e9", "#10b981", "#f59e0b", "#ef4444", "#ec4899", "#8b5cf6", "#14b8a6"];

export const PROJECT_ICONS: Record<string, LucideIcon> = {
  folder: Folder, inbox: Inbox, briefcase: Briefcase, code: Code, home: Home,
  book: BookOpen, heart: Heart, star: Star, rocket: Rocket, lightbulb: Lightbulb,
};

export function ProjectIcon({ name, size = 16, color }: { name: string; size?: number; color?: string }) {
  const Icon = PROJECT_ICONS[name] ?? Folder;
  return <Icon size={size} color={color} aria-hidden />;
}

/** Selecteur de couleur accessible (radio group). */
export function ColorPicker({ value, onChange, label }: { value: string; onChange: (c: string) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-2">
      {PROJECT_COLORS.map((c) => (
        <button
          key={c}
          type="button"
          role="radio"
          aria-checked={value === c}
          aria-label={c}
          onClick={() => onChange(c)}
          className="size-6 rounded-full ring-offset-2 ring-offset-white dark:ring-offset-zinc-900"
          style={{ backgroundColor: c, boxShadow: value === c ? `0 0 0 2px var(--tw-ring-offset-color, #fff), 0 0 0 4px ${c}` : undefined }}
        />
      ))}
    </div>
  );
}
