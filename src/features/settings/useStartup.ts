// Verifications au demarrage de la fenetre principale : assistant de premier lancement + mise a jour.
import { useEffect } from "react";
import { useLocation, useNavigate } from "react-router";
import { useTranslation } from "react-i18next";
import { toast } from "../../components/ui";
import { useSetting } from "../../lib/theme";
import { checkForUpdate } from "./updater";

export function useStartupChecks() {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const { t } = useTranslation();
  // useSetting renvoie le repli (true) tant que les parametres ne sont pas charges : pas de redirection prematuree.
  const onboardingDone = useSetting<boolean>("onboarding.done", true);

  useEffect(() => {
    if (!onboardingDone && !pathname.startsWith("/onboarding")) navigate("/onboarding", { replace: true });
  }, [onboardingDone, pathname, navigate]);

  useEffect(() => {
    checkForUpdate().then((r) => {
      if (r.status === "available") toast("info", t("settings.update.available", { version: r.update.version }));
    });
    // Une seule fois par lancement.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}
