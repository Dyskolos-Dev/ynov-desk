# Ynov Desktop

Application de bureau Windows qui réunit au même endroit les outils d'un étudiant YNOV :

- **Moodle** : cours, fichiers (avec synchronisation locale), devoirs, notifications et notes (celles de l'année scolaire en cours, depuis le 1er septembre) ;
- **Extranet YNOV** : le site affiché tel quel dans la fenêtre de l'application ;
- **Notes (Hyperplanning)** : les notes de la rubrique « Résultats », lues dans la page Hyperplanning de l'étudiant et affichées dans l'application (par matière avec les moyennes, ou les plus récentes d'abord), sur l'accueil et en notification Windows ; la page Hyperplanning elle-même reste à un clic (« Ouvrir Hyperplanning ») ;
- **Messagerie, Teams, OneDrive** et les **sites ajoutés** par l'étudiant (bouton « + » de la barre latérale) : affichés de la même façon, chacun dans sa rubrique ;
- **Calendrier** : échéances Moodle et abonnements iCal (emploi du temps Hyperplanning, etc.) dans une seule vue.

L'application reste dans la zone de notification, peut se lancer au démarrage de Windows et se met à jour toute seule.

Elle se personnalise dans **Paramètres** : thème (Système / Clair / Sombre), couleur d'accent, taille du texte et densité (section **Apparence**), ordre et choix des rubriques de la barre latérale et page ouverte au lancement (section **Barre latérale**). Les changements s'appliquent aussitôt et sont repris dès l'ouverture suivante, sans flash du style par défaut.

> Projet étudiant indépendant, non affilié à YNOV.

## État du projet

Version 0.1.0 : l'ossature est en place (fenêtre, navigation, réglages, mises à jour, base locale, coffre de secrets) ainsi que Moodle, le calendrier iCal et les sites intégrés (extranet, Hyperplanning). Voir le [CHANGELOG](CHANGELOG.md).

### Sites intégrés

Les sites ne sont pas lus par l'application : ils s'affichent tels quels dans la zone de contenu de la fenêtre principale, chacun dans sa rubrique, et l'on s'y connecte sur le site lui-même (compte Microsoft YNOV), automatiquement si le compte YNOV est enregistré dans les paramètres.

| Site                  | Rubrique         | Adresse par défaut                       | Icône         |
| --------------------- | ---------------- | ---------------------------------------- | ------------- |
| Notes (Hyperplanning) | `/grades`        | à coller dans la page                    | GraduationCap |
| Extranet              | `/extranet`      | `https://extranet.ynov.com`              | Globe         |
| Messagerie            | `/site/mail`     | `https://outlook.office.com/mail/`       | Mail          |
| Teams                 | `/site/teams`    | `https://teams.microsoft.com/v2/`        | Users         |
| OneDrive              | `/site/onedrive` | `https://www.office.com/launch/onedrive` | Cloud         |
| Sites ajoutés         | `/site/custom-…` | choisie à l'ajout (`https://`)           | au choix      |

- Chaque site a un identifiant (`extranet`, `hyperplanning`, `mail`, `teams`, `onedrive`, ou `custom-<aléatoire>` pour un site ajouté), lettres minuscules, chiffres et `-` ; sa webview s'appelle `portal-<id>` (l'extranet et Hyperplanning gardent ainsi leur libellé d'avant).
- **Sites ajoutés** : bouton « + » en bas de la liste de la barre latérale ou **Paramètres → Sites** (nom de 1 à 40 caractères, adresse `https://`, icône parmi une vingtaine ; 20 sites au plus). Ils se modifient et se suppriment dans **Paramètres → Sites** (la suppression détruit leur webview et les retire de la barre latérale), se rangent et se masquent dans **Paramètres → Barre latérale** et peuvent servir de page de démarrage ; Ctrl+1…9 suivent l'ordre des rubriques affichées. Réglage `customSites`, validé par `settings::normalize` (entrées invalides et identifiants en double écartés, icône inconnue → Globe).
- **Adresses** : celles de l'extranet et de Hyperplanning se règlent dans **Paramètres → Adresses des services** (comme avant) ou **Paramètres → Sites** ; celles de Messagerie, Teams et OneDrive dans **Paramètres → Sites** (réglage `siteUrls`, « Réinitialiser » rend l'adresse par défaut). Tant qu'Hyperplanning n'a pas d'adresse, sa page propose de la coller.
- La rubrique **Support** (1.0.0) a été retirée : au chargement des réglages, sa place dans la barre latérale, son masquage, son adresse et la page de démarrage `/site/support` (qui redevient l'accueil) sont oubliés (`settings::forget_retired_sites`).
- Chaque site est une webview enfant de la fenêtre principale (`Window::add_child`, fonctionnalité `unstable` de Tauri). Une iframe ne convient pas : Microsoft et ces sites refusent d'être encadrés.
- La webview est créée au premier affichage du site, jamais avant (un site jamais ouvert ne coûte rien), puis seulement masquée : la page reste en place quand on change de rubrique. Elle est aussi masquée quand la fenêtre est réduite dans la zone de notification.
- Tous les sites partagent un dossier de données WebView2 persistant (`%LOCALAPPDATA%\com.ynovdesk.app\extranet-webview`) : la connexion est gardée d'un lancement à l'autre.
- Les liens qui demandent une nouvelle fenêtre s'ouvrent dans la même webview (même site, connexion Microsoft) ou dans le navigateur par défaut ; aucune autre fenêtre n'est créée.
- La webview passe au-dessus du HTML : les fenêtres modales (dont la recherche Ctrl+K) masquent le site tant qu'elles sont ouvertes (`portal.cover()`), et les notifications se rangent au-dessus de la barre latérale.
- Les pages des sites sont distantes : elles n'ont accès à aucune commande de l'application. Quand le focus est dans un site, le clavier va au site (les raccourcis Ctrl+K, Ctrl+1…N reviennent après un clic dans Ynov Desktop).
- Connexion YNOV automatique : si un compte est enregistré dans **Paramètres → Compte YNOV** (Gestionnaire d'identification Windows, clé `ynov.sso`), la page de connexion `https://sso.ynov.com` est remplie et validée (adresse e-mail puis mot de passe), une seule fois par connexion, quel que soit le site qui y mène (`portal/sso.rs`).
- Connexion Microsoft automatique (Messagerie, Teams, OneDrive seulement) : avec le même compte, la connexion `https://login.microsoftonline.com` (ou `login.microsoft.com`) est faite seule : le compte enregistré est choisi dans la liste des comptes, l'adresse e-mail puis le mot de passe sont saisis (seulement si la page le demande pour cette adresse) et « Rester connecté ? » reçoit « Oui », pour que la session soit gardée. Le domaine `ynov.com` est géré par Microsoft (`NameSpaceType` `Managed`) : c'est la page de mot de passe de Microsoft qui s'affiche ; une connexion fédérée vers `sso.ynov.com` serait reprise par le remplissage du CAS. La validation en deux étapes (Authenticator, code) reste à l'utilisateur, rien n'est fait sur une page de déconnexion, et chaque étape n'est validée qu'une fois par connexion (un mot de passe refusé n'est jamais renvoyé ; ni le mot de passe ni le choix du compte ne sont refaits automatiquement avant 2 minutes). Les identifiants ne sont injectés sur aucun autre hôte que ceux-là, en `https`, port par défaut et sans identifiants dans l'adresse.
- Une fois un site affiché, la fenêtre principale a plusieurs webviews : côté Rust, `app.get_webview_window("main")` renvoie alors `None`, utiliser `app.get_window("main")`.

## Stack

| Couche    | Technologies                                                                                                        |
| --------- | ------------------------------------------------------------------------------------------------------------------- |
| Bureau    | [Tauri 2](https://tauri.app) (Rust, édition 2021), installateur NSIS                                                |
| Interface | [SvelteKit 3](https://svelte.dev) en SPA (adapter-static), Svelte 5 (runes), Vite 8                                 |
| Langage   | TypeScript strict                                                                                                   |
| Style     | Tailwind CSS v4, jetons de design dans `src/app.css`, icônes Lucide                                                 |
| Données   | SQLite (rusqlite) dans le dossier de l'application, secrets dans le Gestionnaire d'identification Windows (keyring) |
| Réseau    | reqwest (rustls), scraper (HTML), icalendar (iCal)                                                                  |
| Outillage | pnpm, svelte-check, ESLint, Prettier, rustfmt, clippy                                                               |

Plugins Tauri : updater, process, notification, opener, single-instance, autostart, window-state, dialog, log.

## Prérequis

- Windows 10 ou 11 avec WebView2 (préinstallé sur Windows 11) ;
- [Rust](https://rustup.rs) stable (toolchain MSVC) et les **Build Tools Visual Studio** (charge de travail « Développement Desktop en C++ ») ;
- [Node.js](https://nodejs.org) 22.17 ou plus récent ;
- [pnpm](https://pnpm.io) (`npm i -g pnpm` ou `corepack enable`).

## Démarrer en développement

```powershell
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` lance le serveur Vite (port 1420) puis compile et ouvre l'application ; l'interface se recharge à chaud et le backend Rust est recompilé à chaque modification.

Pour utiliser un autre port, définir `YNOV_DESK_DEV_PORT` et passer la même adresse à Tauri, par exemple avec un fichier `dev-port.json` contenant `{ "build": { "devUrl": "http://localhost:3000" } }` :

```powershell
$env:YNOV_DESK_DEV_PORT = 3000
pnpm tauri dev --config dev-port.json
```

## Scripts

| Commande                | Rôle                                                           |
| ----------------------- | -------------------------------------------------------------- |
| `pnpm dev`              | Serveur Vite seul (interface sans backend, dans un navigateur) |
| `pnpm build`            | Build de l'interface dans `build/`                             |
| `pnpm check`            | Vérification des types (svelte-check)                          |
| `pnpm lint`             | Prettier (vérification) + ESLint                               |
| `pnpm format`           | Formate le code avec Prettier                                  |
| `pnpm tauri <commande>` | CLI Tauri (`dev`, `build`, `icon`…)                            |

Vérification complète, à faire passer avant de proposer une modification :

```powershell
pnpm install; pnpm check; pnpm build
cd src-tauri; cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test
```

## Construire l'installateur

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "<clé privée>"          # ou chemin du fichier de clé
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<mot de passe>"
pnpm tauri build
```

L'installateur NSIS est produit dans `src-tauri/target/release/bundle/nsis/`. Comme `bundle.createUpdaterArtifacts` est activé, la build signe aussi le paquet de mise à jour : sans clé de signature, elle échoue à la fin. Pour une simple build locale sans installateur : `pnpm tauri build --no-bundle`.

### Mises à jour

L'application lit `https://github.com/Dyskolos-Dev/ynov-desk/releases/latest/download/latest.json` (`plugins.updater` dans `src-tauri/tauri.conf.json`). La clé publique `pubkey` vaut `REPLACE_ME` tant que la CI de publication n'est pas en place : générer une paire de clés avec `pnpm tauri signer generate`, mettre la clé publique dans `tauri.conf.json` et garder la clé privée dans les secrets de la CI.

## Organisation du code

```
├── src/                          Interface SvelteKit
│   ├── app.css                   Jetons de design (couleurs clair/sombre, rayons, ombres)
│   ├── app.html                  Page hôte (applique le thème avant le premier rendu)
│   ├── lib/
│   │   ├── api/
│   │   │   ├── types.ts          Types du contrat IPC (miroir de models.rs)
│   │   │   └── index.ts          Une fonction typée par commande Tauri + événements
│   │   ├── components/
│   │   │   ├── layout/           Barre latérale, en-tête de page
│   │   │   ├── portal/           PortalView (site intégré et sa barre d'outils), catalogue des sites (sites.ts), fenêtre SiteDialog
│   │   │   └── ui/               Button, Card, Badge, Spinner, EmptyState, Skeleton, Switch, TextField
│   │   ├── stores/               État partagé (runes) : session, réglages, sites intégrés
│   │   └── theme.ts              Thème système / clair / sombre
│   └── routes/                   Accueil, cours, devoirs, calendrier, notes, extranet, sites (site/[id]), paramètres
├── src-tauri/                    Backend Rust
│   ├── tauri.conf.json           Configuration Tauri (fenêtre, bundle NSIS, updater, CSP)
│   ├── capabilities/default.json Permissions des plugins pour la fenêtre principale
│   └── src/
│       ├── lib.rs                Assemblage : plugins, état, zone de notification, commandes
│       ├── error.rs              AppError, sérialisée en { kind, message }
│       ├── models.rs             Tous les types partagés (camelCase)
│       ├── db.rs                 SQLite : migrations par espace de noms, tables kv et cache
│       ├── secrets.rs            Coffre de secrets (Gestionnaire d'identification Windows)
│       ├── http.rs               Client HTTP commun (rustls)
│       ├── settings.rs           Réglages + commandes get_settings / save_settings
│       ├── auth/                 Connexion Moodle (SSO)
│       ├── moodle/               Cours, fichiers, devoirs, notifications, notes
│       ├── hyperplanning/        Notes Hyperplanning lues dans la page (capture, lecture pure et testée, notifications)
│       ├── portal/               Sites intégrés : webviews enfants (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés)
│       ├── calendar/             Calendrier unifié et abonnements iCal
│       └── updater/              Recherche et installation des mises à jour
├── static/                       Fichiers servis tels quels (favicon)
└── vite.config.ts                Configuration Vite + SvelteKit (remplace svelte.config.js en SvelteKit 3)
```

### Ajouter du code à une fonctionnalité

Chaque fonctionnalité (`auth`, `moodle`, `portal`, `calendar`) vit dans son dossier `src-tauri/src/<fonctionnalité>/` :

- `commands.rs` : les commandes `#[tauri::command]`, déjà enregistrées dans `lib.rs` ;
- `mod.rs` : `MIGRATIONS` (tables SQLite propres à la fonctionnalité, appliquées au démarrage) et `init` (appelée au démarrage pour enregistrer un état ou lancer une tâche de fond).

Le contrat IPC est partagé : un changement dans `models.rs` se reporte dans `src/lib/api/types.ts`, un changement de signature de commande dans `src/lib/api/index.ts`. Les erreurs remontent au frontend sous la forme `{ kind, message }` (`ApiError` côté TypeScript).

## Licence

[MIT](LICENSE)
