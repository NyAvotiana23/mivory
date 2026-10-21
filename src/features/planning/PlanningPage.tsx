import { useTranslation } from "react-i18next";
import PlanningCalendar from "./PlanningCalendar";

export default function PlanningPage() {
  const { t } = useTranslation();
  return (
    <div className="px-6 pt-5 pb-8">
      <h1 className="text-xl font-semibold">{t("planning.globalTitle")}</h1>
      <PlanningCalendar />
    </div>
  );
}
