import { useTranslation } from "react-i18next";
import DashboardView from "./DashboardView";

export default function DashboardPage() {
  const { t } = useTranslation();
  return (
    <div className="mx-auto max-w-6xl px-6 pt-5 pb-8">
      <h1 className="text-xl font-semibold">{t("dashboard.title")}</h1>
      <DashboardView />
    </div>
  );
}
