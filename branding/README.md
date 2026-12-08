`logo-source.png` est le logo d'origine ; `generate-icons.ps1` en tire les maîtres carrés transparents `icon-master.png` (logo complet), `icon-small.png` (« ynov ») et `icon-small-y.png` (« y »).
Il lance ensuite `pnpm tauri icon branding/icon-master.png`, puis refait `icon.ico` (16/24 px « y », 32/48 px « ynov », 64/256 px logo complet), `32x32.png`, le favicon et les logos de l'interface (`src/lib/assets/`).
Pour régénérer, à la racine du dépôt sous Windows : `powershell -ExecutionPolicy Bypass -File branding/generate-icons.ps1`.
