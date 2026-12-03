# Publier une version

Les versions de Ynov Desk sont construites, signées et publiées par GitHub Actions. Les applications installées vérifient ensuite toutes seules la présence d'une nouvelle version et se mettent à jour.

```text
scripts/release.ps1 → commit + tag vX.Y.Z → push du tag → workflow « Release »
   → installateur NSIS + signature (.sig) + latest.json attachés à la GitHub Release
   → les applications installées lisent latest.json, vérifient la signature et se mettent à jour
```

## Mise en place (une seule fois)

### 1. Générer la clé de signature

Les mises à jour sont signées : l'application refuse toute mise à jour qui ne l'est pas avec la clé correspondant à la clé publique embarquée.

```powershell
pwsh scripts/gen-updater-key.ps1
```

Le script lance `pnpm tauri signer generate` et écrit la clé privée dans `%USERPROFILE%\.tauri\ynov-desk.key` (et la clé publique dans `ynov-desk.key.pub`), **jamais dans le dépôt**. Choisis un mot de passe solide quand il est demandé, puis affichage de la clé publique et des commandes de l'étape 2.

> **Sauvegarde la clé privée et son mot de passe** (gestionnaire de mots de passe, par exemple). Si tu les perds, les applications déjà installées ne pourront plus se mettre à jour : il faudrait publier une nouvelle clé et demander à chacun de réinstaller l'application. Ne les commite jamais (`*.key` est dans `.gitignore`).

### 2. Déclarer les secrets GitHub

Avec la [CLI GitHub](https://cli.github.com) connectée (`gh auth login`), depuis le dépôt :

```powershell
Get-Content -Raw "$env:USERPROFILE\.tauri\ynov-desk.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

Ou dans l'interface : _Settings → Secrets and variables → Actions → New repository secret_.

| Secret                               | Contenu                                    |
| ------------------------------------ | ------------------------------------------ |
| `TAURI_SIGNING_PRIVATE_KEY`          | Contenu du fichier `ynov-desk.key`         |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Mot de passe choisi à la génération de clé |

`GITHUB_TOKEN` est fourni automatiquement par GitHub Actions (le workflow demande la permission `contents: write` pour créer la release).

### 3. Renseigner la clé publique et le dépôt dans `tauri.conf.json`

Dans `src-tauri/tauri.conf.json` :

```json
"plugins": {
  "updater": {
    "endpoints": [
      "https://github.com/<OWNER>/ynov-desk/releases/latest/download/latest.json"
    ],
    "pubkey": "<contenu de ynov-desk.key.pub>"
  }
}
```

- `pubkey` : la clé publique affichée par `gen-updater-key.ps1` (le contenu complet de `ynov-desk.key.pub`, sur une ligne) ;
- `<OWNER>` : le compte ou l'organisation GitHub propriétaire du dépôt. Le dépôt doit être **public** : l'application télécharge `latest.json` sans authentification.

Commite cette modification **avant** la première version : une application construite avec la mauvaise clé publique (ou `REPLACE_ME`) ne pourra jamais installer de mise à jour.

### 4. Vérifier le dépôt

- _Settings → Actions → General → Workflow permissions_ : « Read and write permissions » est recommandé ; le workflow déclare de toute façon `contents: write`.
- Le workflow **CI** (`.github/workflows/ci.yml`) s'exécute à chaque push et pull request (`pnpm check`, `pnpm build`, `cargo fmt`, `clippy`, `cargo test`). Tu peux le rendre obligatoire via une règle de protection de branche.

## Publier une version

1. S'assurer que `main` est à jour et que la CI est verte.
2. Noter les changements dans la section `## [Unreleased]` de `CHANGELOG.md` (rubriques _Ajouté_, _Modifié_, _Corrigé_, _Supprimé_).
3. Lancer le script de version, qui est **la seule manière** de modifier le numéro de version :

    ```powershell
    pwsh scripts/release.ps1 0.2.0
    ```

    Il met à jour `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` et `src-tauri/tauri.conf.json` de façon cohérente, déplace `[Unreleased]` vers une section `## [0.2.0] - <date>` du changelog, puis affiche les commandes à lancer. Option `-DryRun` pour simuler.

4. Relire (`git diff`), puis lancer les commandes affichées :

    ```powershell
    git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json CHANGELOG.md
    git commit -m "chore(release): v0.2.0"
    git tag v0.2.0
    git push origin main --follow-tags
    ```

5. Le push du tag `v0.2.0` déclenche le workflow **Release** (onglet _Actions_, comptez 10 à 20 minutes). Il :
    - construit l'installateur NSIS sur `windows-latest` ;
    - signe les artefacts de mise à jour avec `TAURI_SIGNING_PRIVATE_KEY` ;
    - crée la GitHub Release `v0.2.0` avec des notes générées automatiquement ;
    - y attache l'installateur, sa signature `.sig` et `latest.json`.

6. Vérifier la release : l'installateur (`Ynov.Desk_0.2.0_x64-setup.exe` ou similaire), sa signature `.sig` et `latest.json` y figurent, et l'URL `https://github.com/<OWNER>/ynov-desk/releases/latest/download/latest.json` renvoie un JSON dont `version` vaut `0.2.0`.

Les applications installées détectent la nouvelle version lors de leur recherche de mises à jour, la téléchargent, vérifient la signature puis l'installent en mode passif (`installMode: passive`).

Les préversions ne sont pas gérées : la release est toujours publiée comme version stable et `latest.json` est servi à tous les utilisateurs.

## Dépannage

| Symptôme                                                          | Cause probable                                                                                     |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| La release échoue avec « failed to decode secret key »            | `TAURI_SIGNING_PRIVATE_KEY` mal copié (utiliser la commande `Get-Content -Raw … \| gh secret set`) |
| La release échoue avec « incorrect updater private key password » | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ne correspond pas à la clé                                    |
| L'application ne trouve jamais de mise à jour                     | `OWNER` faux dans l'endpoint, dépôt privé, ou version du tag identique à celle déjà installée      |
| « signature verification failed » à l'installation                | La clé publique de `tauri.conf.json` ne correspond pas à la clé privée qui a signé la release      |
| Le tag existe mais le workflow ne démarre pas                     | Le tag ne commence pas par `v`, ou le workflow n'était pas encore présent sur le commit taggé      |
| Refaire une release ratée                                         | Supprimer la release et le tag (`gh release delete vX.Y.Z --cleanup-tag`), corriger, puis retaguer |
