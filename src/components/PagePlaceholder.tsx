import { useTranslation } from "react-i18next";

/** Page vide en attendant le chantier proprietaire. Remplacer par la vraie page. */
export function PagePlaceholder({ titleKey, hint }: { titleKey: string; hint?: string }) {
  const { t } = useTranslation();
  return (
    <div className="p-6">
      <h1 className="text-xl font-semibold">{t(titleKey)}</h1>
      <p className="mt-2 text-zinc-500">{hint ?? t("common.comingSoon")}</p>
    </div>
  );
}
