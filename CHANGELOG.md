# Changelog

Toutes les modifications notables de Ynov Desk sont consignées dans ce fichier.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Unreleased]

### Ajouté

- Rubrique **Extranet** : l'extranet YNOV s'affiche tel quel dans la fenêtre de l'application (webview intégrée), avec une barre d'outils « Retour à l'accueil du site », « Recharger » et « Ouvrir dans le navigateur ».
- Rubrique **Notes (Hyperplanning)** : la page Hyperplanning des notes s'affiche dans la fenêtre ; tant que son adresse n'est pas renseignée, la page propose de la coller. Les notes Moodle restent consultables dans le second onglet.
- Réglage « Hyperplanning (notes) » (`hyperplanningUrl`) dans Paramètres → Adresses des services.
- Section **Paramètres → Compte YNOV** : l'adresse e-mail et le mot de passe YNOV, rangés dans le Gestionnaire d'identification Windows, remplissent automatiquement la connexion `sso.ynov.com` de l'extranet et d'Hyperplanning (une seule tentative par connexion, aucun autre site).
- La connexion à l'extranet et à Hyperplanning (compte Microsoft) est gardée d'un lancement à l'autre ; une connexion faite avec l'ancienne fenêtre de l'extranet est reprise.

### Modifié

- Les liens des sites intégrés qui demandent une nouvelle fenêtre s'ouvrent dans le site ou dans le navigateur par défaut, sans fenêtre supplémentaire.
- Les fenêtres modales (dont la recherche Ctrl+K) masquent le site intégré pendant qu'elles sont ouvertes ; les notifications s'affichent au-dessus de la barre latérale quand un site est à l'écran.
- L'accueil n'affiche plus la carte « Dernières notes » ; l'écran de bienvenue ne propose plus que la connexion à Moodle.

### Supprimé

- Lecture de l'extranet par l'application (profil, notes, absences, emploi du temps) et commandes `extranet_profile`, `extranet_grades`, `extranet_absences`, `extranet_schedule`, `extranet_login`, `extranet_logout` ; l'emploi du temps de l'extranet ne fait plus partie du calendrier. Les anciens cookies de l'extranet sont effacés du coffre de secrets au démarrage.

## [0.1.0] - 2026-12-03

### Ajouté

- Ossature de l'application de bureau Windows (Tauri 2, SvelteKit 3, Svelte 5) : fenêtre principale, navigation, thème système / clair / sombre.
- Réglages persistants, base locale SQLite et coffre de secrets (Gestionnaire d'identification Windows).
- Zone de notification, lancement au démarrage de Windows, instance unique et mémorisation de la taille de la fenêtre.
- Mises à jour automatiques signées (tauri-plugin-updater, publication via GitHub Releases).
- Contrat IPC complet pour Moodle, l'extranet YNOV et le calendrier (les fonctionnalités renvoient encore `notImplemented`).
- Intégration continue GitHub Actions et publication automatisée des versions.
