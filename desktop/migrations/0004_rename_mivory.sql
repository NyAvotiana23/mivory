-- Renommage de l'application ai-note -> Mivory : le projet par defaut portait l'ancien nom.
-- Seulement s'il n'a pas ete renomme par l'utilisateur.
UPDATE projects SET name = 'Mivory'
WHERE id = '00000000-0000-4000-8000-000000000001' AND name = 'ai-note';
