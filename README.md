# Ynov Desk

Application de bureau Windows qui réunit au même endroit les outils d'un étudiant YNOV :

- **Moodle** : cours, fichiers (avec synchronisation locale), devoirs, notifications et notes ;
- **Extranet YNOV** : profil, notes, absences et emploi du temps ;
- **Calendrier** : emploi du temps, échéances Moodle et abonnements iCal (Hyperplanning, etc.) dans une seule vue.

L'application reste dans la zone de notification, peut se lancer au démarrage de Windows et se met à jour toute seule.

> Projet étudiant indépendant, non affilié à YNOV.

## État du projet

Version 0.1.0 : l'ossature est en place (fenêtre, navigation, réglages, mises à jour, base locale, coffre de secrets) et toutes les commandes du contrat IPC existent. Les fonctionnalités Moodle, extranet et calendrier renvoient encore l'erreur `notImplemented`.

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
│   │   │   └── ui/               Button, Card, Badge, Spinner, EmptyState, Skeleton, Switch, TextField
│   │   ├── stores/               État partagé (runes) : session, réglages
│   │   └── theme.ts              Thème système / clair / sombre
│   └── routes/                   Accueil, cours, devoirs, calendrier, notes & absences, paramètres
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
│       ├── auth/                 Connexion Moodle (SSO) et extranet
│       ├── moodle/               Cours, fichiers, devoirs, notifications, notes
│       ├── extranet/             Profil, notes, absences, emploi du temps
│       ├── calendar/             Calendrier unifié et abonnements iCal
│       └── updater/              Recherche et installation des mises à jour
├── static/                       Fichiers servis tels quels (favicon)
└── vite.config.ts                Configuration Vite + SvelteKit (remplace svelte.config.js en SvelteKit 3)
```

### Ajouter du code à une fonctionnalité

Chaque fonctionnalité (`auth`, `moodle`, `extranet`, `calendar`) vit dans son dossier `src-tauri/src/<fonctionnalité>/` :

- `commands.rs` : les commandes `#[tauri::command]`, déjà enregistrées dans `lib.rs` ;
- `mod.rs` : `MIGRATIONS` (tables SQLite propres à la fonctionnalité, appliquées au démarrage) et `init` (appelée au démarrage pour enregistrer un état ou lancer une tâche de fond).

Le contrat IPC est partagé : un changement dans `models.rs` se reporte dans `src/lib/api/types.ts`, un changement de signature de commande dans `src/lib/api/index.ts`. Les erreurs remontent au frontend sous la forme `{ kind, message }` (`ApiError` côté TypeScript).

## Licence

[MIT](LICENSE)
