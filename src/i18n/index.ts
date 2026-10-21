import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import fr from "./fr.json";
import en from "./en.json";

// Un seul namespace ("translation") ; chaque chantier ajoute son objet de premier niveau
// (ex. "kanban": {...}) dans fr.json ET en.json. Utilisation : t("kanban.title").
i18n.use(initReactI18next).init({
  resources: { fr: { translation: fr }, en: { translation: en } },
  lng: "fr",
  fallbackLng: "fr",
  interpolation: { escapeValue: false },
});

export default i18n;
