<#
.SYNOPSIS
  Genere la paire de cles de signature des mises a jour (tauri signer).

.DESCRIPTION
  La cle privee est ecrite dans %USERPROFILE%\.tauri\ynov-desk.key, jamais dans
  le depot. Le script affiche ensuite la cle publique (a coller dans
  plugins.updater.pubkey de src-tauri/tauri.conf.json) et les commandes
  `gh secret set` a lancer pour configurer GitHub.

  Sauvegarde la cle privee ET son mot de passe (gestionnaire de mots de passe) :
  sans eux, les applications deja installees ne pourront plus se mettre a jour.

.EXAMPLE
  pwsh scripts/gen-updater-key.ps1
  pwsh scripts/gen-updater-key.ps1 -Force   # ecrase une cle existante (dangereux)
#>
[CmdletBinding()]
param([switch]$Force)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$keyDir = Join-Path $env:USERPROFILE '.tauri'
$keyPath = Join-Path $keyDir 'ynov-desk.key'
$pubPath = "$keyPath.pub"

if ((Test-Path $keyPath) -and -not $Force) {
  throw "La cle $keyPath existe deja. Relance avec -Force pour l'ecraser (les applis deja installees ne pourront plus se mettre a jour avec une nouvelle cle)."
}
New-Item -ItemType Directory -Force $keyDir | Out-Null

Push-Location $root
try {
  Write-Host "Generation de la cle (un mot de passe va etre demande)..." -ForegroundColor Cyan
  $tauriArgs = @('tauri', 'signer', 'generate', '-w', $keyPath)
  if ($Force) { $tauriArgs += '-f' }
  & pnpm @tauriArgs
  if ($LASTEXITCODE -ne 0) { throw "pnpm tauri signer generate a echoue (code $LASTEXITCODE)." }
}
finally { Pop-Location }

if (-not (Test-Path $pubPath)) { throw "Cle publique introuvable : $pubPath" }
$pub = (Get-Content -Raw $pubPath).Trim()

Write-Host @"

=== Cle publique ===
$pub

A coller dans src-tauri/tauri.conf.json :
  "plugins": { "updater": { "pubkey": "<la cle ci-dessus>" } }

=== Secrets GitHub (a lancer depuis le depot, avec gh connecte) ===
  Get-Content -Raw "$keyPath" | gh secret set TAURI_SIGNING_PRIVATE_KEY
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
(la 2e commande te demande le mot de passe saisi a la generation)

Cle privee : $keyPath
Ne la commite jamais et sauvegarde-la avec son mot de passe.
"@ -ForegroundColor Green
