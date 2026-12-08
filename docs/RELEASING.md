# Publier une version

Les versions de Ynov Desktop sont construites, signées et publiées par GitHub Actions. Les applications installées vérifient ensuite toutes seules la présence d'une nouvelle version et se mettent à jour.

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

6. Vérifier la release : l'installateur (`Ynov.Desktop_0.2.0_x64-setup.exe` ou similaire), sa signature `.sig` et `latest.json` y figurent, et l'URL `https://github.com/<OWNER>/ynov-desk/releases/latest/download/latest.json` renvoie un JSON dont `version` vaut `0.2.0`.

Les applications installées détectent la nouvelle version lors de leur recherche de mises à jour, la téléchargent, vérifient la signature puis l'installent en mode passif (`installMode: passive`).

Les préversions ne sont pas gérées : la release est toujours publiée comme version stable et `latest.json` est servi à tous les utilisateurs.

## Changement de nom « Ynov Desk » → « Ynov Desktop »

Jusqu'à 0.2.0, l'application s'appelait **Ynov Desk**. L'installateur NSIS de Tauri tire du `productName` le dossier d'installation (`%LOCALAPPDATA%\<productName>`), le raccourci du menu Démarrer, l'entrée de **Applications installées** (clé `HKCU\…\Uninstall\<productName>`) et la clé du fabricant (`HKCU\Software\<publisher>\<productName>`) ; le démarrage automatique (`tauri-plugin-autostart`) nomme sa valeur `HKCU\…\CurrentVersion\Run` d'après le `productName` lui aussi. Sans précaution, la mise à jour automatique depuis 0.2.0 (installateur lancé avec `/P /UPDATE /R`) installerait **Ynov Desktop** à côté de **Ynov Desk**.

### Ce qui ne change pas

Les données sont rangées sous des noms qui restent les mêmes :

| Élément                                              | Valeur                                                                 |
| ---------------------------------------------------- | ---------------------------------------------------------------------- |
| Identifiant (`identifier`)                           | `com.ynovdesk.app`                                                     |
| Base, réglages, journaux, données WebView2           | `%APPDATA%\com.ynovdesk.app`, `%LOCALAPPDATA%\com.ynovdesk.app`        |
| Identifiants (Gestionnaire d'identification Windows) | service `com.ynovdesk.app` (`secrets.rs`)                              |
| Mises à jour                                         | même endpoint (`Dyskolos-Dev/ynov-desk`) et même clé publique `pubkey` |
| Nom de l'exécutable, crate, clés `localStorage`      | `ynov-desk.exe`, `ynov-desk`, `ynov-desk:*`                            |
| Schéma de connexion Moodle                           | `ynovdesk://`                                                          |

### Ce que fait l'installateur (`src-tauri/windows/installer-hooks.nsh`)

Déclaré dans `bundle > windows > nsis > installerHooks`. Avant de copier les fichiers (`NSIS_HOOK_PREINSTALL`), si une installation **Ynov Desk** existe pour l'utilisateur courant (clé `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Ynov Desk`) :

1. il lit son dossier (`HKCU\Software\Ynov Desk\Ynov Desk`, sinon `InstallLocation`) et son exécutable (`MainBinaryName`) ;
2. il ferme cet exécutable s'il tourne encore, avec le même contrôle que pour le nouveau : sans question en mode passif ou silencieux (mise à jour automatique), après accord en mode interactif (Annuler arrête l'installation avant toute suppression) ;
3. il supprime les raccourcis `Ynov Desk.lnk` du menu Démarrer et du Bureau **s'ils visent cet exécutable**, et retient lesquels existaient ;
4. il supprime `ynov-desk.exe` et `uninstall.exe` de l'ancien dossier, puis ce dossier **seulement s'il est vide** (un fichier verrouillé l'est au redémarrage) ; rien si l'ancien dossier est aussi le nouveau ;
5. il supprime les clés `Uninstall\Ynov Desk` et `Software\Ynov Desk\Ynov Desk` (et `Software\Ynov Desk` si elle est vide), ainsi que les valeurs de démarrage automatique `Run\Ynov Desk` et `Explorer\StartupApproved\Run\Ynov Desk`, qui visaient l'exécutable supprimé.

Après la copie (`NSIS_HOOK_POSTINSTALL`), il recrée sous le nom **Ynov Desktop** les raccourcis du menu Démarrer et du Bureau qui existaient (le modèle de Tauri n'en crée aucun en mode `/UPDATE`), avec l'AppUserModelID `com.ynovdesk.app` qui donne leur nom et leur icône aux notifications, et fait viser le nouvel exécutable à l'épingle de la barre des tâches (`…\User Pinned\TaskBar\Ynov Desk.lnk`), sans la renommer : Windows ne laisse pas un programme épingler.

Au premier lancement de **Ynov Desktop** (build de release), si le réglage **Lancer au démarrage de Windows** est activé, l'application crée sa valeur `Run\Ynov Desktop` (`settings::restore_autostart`, une seule fois par nom d'application, pour ne pas réactiver à chaque lancement un démarrage désactivé ensuite dans le Gestionnaire des tâches). L'installateur relance l'application après une mise à jour automatique (`/R`).

### Pourquoi les données ne sont pas supprimées

- L'ancien désinstalleur **n'est pas lancé** : c'est lui qui, case « Supprimer les données de l'application » cochée ou option `/DELETEAPPDATA`, efface `%APPDATA%\com.ynovdesk.app` et `%LOCALAPPDATA%\com.ynovdesk.app`. Il retirerait aussi les épingles et les listes de raccourcis.
- Le point d'extension ne supprime que deux fichiers nommés (`Delete`, jamais `RMDir /r`), des raccourcis qui visent l'ancien exécutable et des clés de registre propres à l'ancienne installation ; aucun chemin sous `com.ynovdesk.app`, aucun identifiant du Gestionnaire d'identification, rien dans `Documents`.
- Le dossier de téléchargement des cours garde son ancien nom s'il existe : `Documents\Ynov Desk` reste utilisé ; `Documents\Ynov Desktop` ne sert qu'aux nouvelles installations (`moodle::files::default_download_root`).

### Tester la migration sans toucher à une vraie installation

`YD_LEGACY_NAME` et `YD_LEGACY_PUBLISHER` (ancien nom et ancien fabricant) se redéfinissent avant d'inclure le fichier. Pour un essai local : un fichier `test-hooks.nsh` qui définit `YD_LEGACY_NAME "YD Hook Legacy"` (et `YD_LEGACY_PUBLISHER`) puis inclut `installer-hooks.nsh` ; une fausse installation « YD Hook Legacy » (dossier sous `%LOCALAPPDATA%`, clés `Uninstall` et `Software`, raccourcis, valeur `Run`) ; puis un installateur construit avec un autre nom et un autre identifiant (`pnpm tauri build --debug --bundles nsis --config <fichier>` avec `productName`, `identifier`, `bundle.publisher`, `bundle.createUpdaterArtifacts: false` et `bundle.windows.nsis.installerHooks` vers `test-hooks.nsh`), lancé avec `/P /UPDATE`.

## Dépannage

| Symptôme                                                          | Cause probable                                                                                     |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| La release échoue avec « failed to decode secret key »            | `TAURI_SIGNING_PRIVATE_KEY` mal copié (utiliser la commande `Get-Content -Raw … \| gh secret set`) |
| La release échoue avec « incorrect updater private key password » | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ne correspond pas à la clé                                    |
| L'application ne trouve jamais de mise à jour                     | `OWNER` faux dans l'endpoint, dépôt privé, ou version du tag identique à celle déjà installée      |
| « signature verification failed » à l'installation                | La clé publique de `tauri.conf.json` ne correspond pas à la clé privée qui a signé la release      |
| Le tag existe mais le workflow ne démarre pas                     | Le tag ne commence pas par `v`, ou le workflow n'était pas encore présent sur le commit taggé      |
| Refaire une release ratée                                         | Supprimer la release et le tag (`gh release delete vX.Y.Z --cleanup-tag`), corriger, puis retaguer |
