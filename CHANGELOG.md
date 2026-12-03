# Changelog

Toutes les modifications notables de Ynov Desk sont consignées dans ce fichier.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Unreleased]

## [0.1.0] - 2026-12-03

### Ajouté

- Ossature de l'application de bureau Windows (Tauri 2, SvelteKit 3, Svelte 5) : fenêtre principale, navigation, thème système / clair / sombre.
- Réglages persistants, base locale SQLite et coffre de secrets (Gestionnaire d'identification Windows).
- Zone de notification, lancement au démarrage de Windows, instance unique et mémorisation de la taille de la fenêtre.
- Mises à jour automatiques signées (tauri-plugin-updater, publication via GitHub Releases).
- Contrat IPC complet pour Moodle, l'extranet YNOV et le calendrier (les fonctionnalités renvoient encore `notImplemented`).
- Intégration continue GitHub Actions et publication automatisée des versions.
