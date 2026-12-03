# Extranet YNOV : fonctionnement et hypothèses

Les pages réelles de l'extranet n'étaient pas accessibles pendant le développement. Ce
document liste **ce qui a été supposé**, pour savoir quoi vérifier (et où corriger) au premier
essai avec un vrai compte.

## Connexion (`login.rs`)

- L'URL de l'extranet vient des réglages (`extranetBaseUrl`, par défaut
  `https://extranet.ynov.com`).
- `extranet_login` ouvre une fenêtre Tauri `extranet-login` sur cette URL. L'extranet est
  supposé rediriger vers la **connexion Microsoft** (Entra ID / Azure AD), MFA comprise.
  La connexion par identifiant et mot de passe (`credentials`) est refusée avec un message
  clair : on ne peut pas remplir le formulaire Microsoft à la place de l'utilisateur.
- **Fin de connexion** : une page chargée sur l'hôte de l'extranet (ou un sous-domaine)
  dont le chemin ne contient pas de segment de connexion (`login`, `signin`, `connexion`,
  `sso`, `oauth`, `saml`, `cas`, `adfs`…, voir `client.rs::LOGIN_MARKERS`).
- Les cookies sont lus avec `WebviewWindow::cookies_for_url` pour l'URL de base et la page
  atteinte, puis **vérifiés** : `GET /` avec reqwest et ces cookies doit répondre sans
  redirection vers une page de connexion. Sinon on attend la page suivante.
- Délai : 10 minutes. Fermer la fenêtre annule (`notAuthenticated`).
- La fenêtre a son propre dossier WebView2 (`<AppLocalData>/extranet-webview`), supprimé à
  la déconnexion pour pouvoir changer de compte.

## Session (`session.rs`)

- Cookies dans le Gestionnaire d'identification Windows, découpés en morceaux de 1 000
  caractères (`extranet.session` = nombre de morceaux, `extranet.session.N` = contenu) car
  un secret Windows est limité à 2 560 octets.
- Résumé sans secret (`Session`) dans la table `kv`, clé `extranet.session` : c'est ce que
  renvoie `crate::extranet::session(app)` pour `auth_status`.
- **Session expirée** (`client.rs::check_session`) si une réponse :
    - a le statut 401 ou 403 ;
    - a été redirigée hors de l'hôte de l'extranet (ex. `login.microsoftonline.com`) ;
    - a été redirigée vers une page de connexion de l'extranet ;
    - contient un champ `type="password"`.

    La session est alors oubliée, `auth-changed` est émis et la commande renvoie
    `notAuthenticated` (« la session de l'extranet a expiré »). Changer l'URL de l'extranet
    dans les réglages invalide aussi la session.

## Pages (`pages.rs`)

| Donnée          | Chemin supposé                              | Commande            |
| --------------- | ------------------------------------------- | ------------------- |
| Profil          | `/profil`                                   | `extranet_profile`  |
| Notes           | `/notes`                                    | `extranet_grades`   |
| Absences        | `/absences`                                 | `extranet_absences` |
| Emploi du temps | `/planning?start=AAAA-MM-JJ&end=AAAA-MM-JJ` | `extranet_schedule` |

Pour l'emploi du temps, `start`/`end` sont des jours en heure de Paris, fin exclue
(convention FullCalendar). **Ce sont les premières lignes à corriger** si l'extranet utilise
d'autres adresses ou une API JSON.

## Analyse des pages (`parse/`)

Chaque page a son module ; ses listes d'alias (libellés acceptés) sont en tête de fichier.
L'analyse ne dépend ni des classes CSS ni de la position des colonnes :

- **HTML, tableaux** (`parse/table.rs`) : on prend les tableaux dont les en-têtes (`<th>` ou
  première ligne) contiennent les colonnes attendues, comparées sans accents ni casse, en
  égalité ou en préfixe (`Note /20` correspond à `note`). Une ligne d'une seule cellule
  (`colspan`) est un regroupement (ex. « Semestre 1 »).
- **HTML, fiche** (`parse/records.rs::labelled_values`) : `dl > dt + dd`, lignes de tableau
  à deux cellules, `label[for]` + champ, attributs `data-field` (+ `data-value`).
- **JSON** : liste d'objets à la racine ou sous une clé usuelle (`events`, `grades`,
  `absences`, `data`, `items`…), objets imbriqués aplatis sur un niveau ; les clés
  `camelCase` sont lues comme des libellés (`firstName` → `first name`).

| Page            | Colonnes / champs obligatoires                                           | Facultatifs                                                                                         |
| --------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------- |
| Profil          | Nom + Prénom (ou un nom complet : `DUPONT Marie`)                        | N° étudiant, Email, Formation, Campus, Promotion, photo (`img.avatar`…)                             |
| Notes           | Matière (Module, Cours…) + Note (Résultat, Moyenne…)                     | Évaluation, Coef., Sur/Barème (ou `/20` dans la cellule ou l'en-tête), Date, Appréciation, Semestre |
| Absences        | Date + une colonne parmi Début/Horaire/Durée/Matière/Type/Justifiée      | Fin, Motif ; `Type` contenant « retard » = retard                                                   |
| Emploi du temps | Date + Début (ou `start` ISO 8601) + Intitulé (Matière, Cours, `title`…) | Fin, Salle, Intervenant, Type, Description, `allDay`, `id`                                          |

Autres conventions supposées :

- nombres à la française (`14,50`), dates `JJ/MM/AAAA` (ou ISO), heures `08:30` / `8h30`,
  plages `09:00 - 12:00` ou `14h30 à 16h30` dans une seule cellule ;
- heures sans décalage = **heure de Paris** ;
- une page sans tableau mais avec un message « Aucune note / Aucune absence / Aucun cours »
  donne une liste vide ;
- une ligne de note sans valeur (évaluation pas encore corrigée) est ignorée.

**Quand l'analyse échoue**, la commande renvoie l'erreur `parse` avec le message « la page
de l'extranet a changé (page) : détail » — jamais de panique. Les tests (`cargo test
extranet::`) utilisent des pages synthétiques dans `fixtures/` : au premier accès réel,
enregistrer une page anonymisée dans `fixtures/` et ajuster les alias jusqu'à ce que le test
correspondant passe.

## Cache et hors ligne

- Profil, notes et absences : dernière réponse dans la table `cache` (`extranet:*`),
  renvoyée si le réseau est indisponible.
- Emploi du temps : cache des périodes téléchargées (`extranet:schedule`), réutilisé
  30 minutes par le calendrier unifié, lu sans réseau par les rappels, rafraîchi par la
  synchronisation du calendrier (7 jours passés, 60 jours à venir).
- La déconnexion vide tout le cache `extranet:*`.

## Erreurs

`AppError` n'a pas de variantes `ExtranetChanged` / `AuthExpired` : `error.rs` utilise
`Parse` (« la page de l'extranet a changé ») et `NotAuthenticated` (« la session de
l'extranet a expiré »). Si ces variantes sont ajoutées, seules les fonctions de `error.rs`
sont à modifier.
