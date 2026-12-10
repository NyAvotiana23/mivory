-- F-NOTIF-01 : heure d'echeance optionnelle et rappel « echeance dans l'heure ».
-- due_time : HH:MM en heure locale, seulement si due_date est renseignee.
ALTER TABLE tasks ADD COLUMN due_time TEXT;
-- Echeance (YYYY-MM-DDTHH:MM) pour laquelle le rappel a deja ete affiche : un seul rappel par echeance.
ALTER TABLE tasks ADD COLUMN due_reminded_for TEXT;
