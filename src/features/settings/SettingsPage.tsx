// Parametres par categories (F-SET-02). Routes : /settings/<categorie>.
import type { ComponentType } from "react";
import { NavLink, Navigate, Route, Routes } from "react-router";
import { useTranslation } from "react-i18next";
import clsx from "clsx";
import { AdvancedSection, AiSection, AudioSection, CaptureSection, GeneralSection, LanguagesSection, WidgetSection } from "./sections";
import { NotificationsSection } from "./NotificationsSettings";
import { DataSection } from "./DataSettings";

const CATEGORIES: { id: string; Component: ComponentType }[] = [
  { id: "general", Component: GeneralSection },
  { id: "capture", Component: CaptureSection },
  { id: "widget", Component: WidgetSection },
  { id: "ai", Component: AiSection },
  { id: "languages", Component: LanguagesSection },
  { id: "audio", Component: AudioSection },
  { id: "notifications", Component: NotificationsSection },
  { id: "data", Component: DataSection },
  { id: "advanced", Component: AdvancedSection },
];

export default function SettingsPage() {
  const { t } = useTranslation();
  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-6 p-6 md:flex-row">
      <nav aria-label={t("settings.categoriesLabel")} className="flex shrink-0 gap-1 overflow-x-auto md:w-48 md:flex-col">
        <h1 className="mb-2 hidden px-2.5 text-xl font-semibold md:block">{t("nav.settings")}</h1>
        {CATEGORIES.map((c) => (
          <NavLink
            key={c.id}
            to={`/settings/${c.id}`}
            className={({ isActive }) =>
              clsx(
                "rounded-lg px-2.5 py-1.5 text-sm whitespace-nowrap transition-colors",
                isActive
                  ? "bg-indigo-50 font-medium text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300"
                  : "text-zinc-700 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800/70",
              )
            }
          >
            {t(`settings.categories.${c.id}`)}
          </NavLink>
        ))}
      </nav>
      <div className="min-w-0 flex-1">
        <Routes>
          <Route index element={<Navigate to="general" replace />} />
          {CATEGORIES.map(({ id, Component }) => (
            <Route
              key={id}
              path={id}
              element={
                <div className="flex flex-col gap-6">
                  <h2 className="sr-only">{t(`settings.categories.${id}`)}</h2>
                  <Component />
                </div>
              }
            />
          ))}
          <Route path="*" element={<Navigate to="general" replace />} />
        </Routes>
      </div>
    </div>
  );
}
