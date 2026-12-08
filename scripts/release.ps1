<#
.SYNOPSIS
  Prepare une nouvelle version de Ynov Desktop.

.DESCRIPTION
  - Met a jour la version dans package.json, src-tauri/Cargo.toml,
    src-tauri/Cargo.lock (entree ynov-desk) et src-tauri/tauri.conf.json.
  - Deplace le contenu de "## [Unreleased]" de CHANGELOG.md vers une nouvelle
    section datee.
  - Affiche les commandes git a lancer pour commiter, tagger et pousser.
  Le script ne lance AUCUNE commande git : c'est a toi de le faire.

.EXAMPLE
  pwsh scripts/release.ps1 0.2.0
  pwsh scripts/release.ps1 -Version 0.2.0 -DryRun
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory, Position = 0)]
  [string]$Version,

  # Affiche ce qui serait modifie sans ecrire de fichier.
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)

$Version = $Version.TrimStart('v')
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
  throw "Version invalide : '$Version' (attendu : X.Y.Z, par ex. 0.2.0 ou 0.2.0-beta.1)."
}

function Read-Text([string]$Path) { [IO.File]::ReadAllText($Path, $utf8) }

# Remplace la premiere occurrence de $Pattern (groupes 1 et 3 conserves) et
# renvoie le nouveau texte ainsi que l'ancienne version.
function Set-FirstVersion([string]$Text, [string]$Pattern, [string]$New) {
  $rx = New-Object System.Text.RegularExpressions.Regex($Pattern, 'Multiline')
  $m = $rx.Match($Text)
  if (-not $m.Success) { throw "Version introuvable avec le motif $Pattern" }
  $out = $Text.Substring(0, $m.Index) + $m.Groups[1].Value + $New + $m.Groups[3].Value + $Text.Substring($m.Index + $m.Length)
  [pscustomobject]@{ Text = $out; Old = $m.Groups[2].Value }
}

$targets = @(
  @{ Path = 'package.json'; Pattern = '^(\s*"version":\s*")([^"]+)(")' },
  @{ Path = 'src-tauri/tauri.conf.json'; Pattern = '^(\s*"version":\s*")([^"]+)(")' },
  @{ Path = 'src-tauri/Cargo.toml'; Pattern = '^(version\s*=\s*")([^"]+)(")' },
  @{ Path = 'src-tauri/Cargo.lock'; Pattern = '(?<=^name = "ynov-desk"\n)(version = ")([^"]+)(")' }
)

# 1) Calculer toutes les modifications avant d'ecrire quoi que ce soit.
$pending = @()
$olds = @()
foreach ($t in $targets) {
  $file = Join-Path $root $t.Path
  if (-not (Test-Path $file)) { throw "Fichier introuvable : $($t.Path)" }
  $r = Set-FirstVersion (Read-Text $file) $t.Pattern $Version
  $olds += $r.Old
  $pending += @{ File = $file; Rel = $t.Path; Text = $r.Text; Old = $r.Old }
}
$current = $olds[0]
if (($olds | Select-Object -Unique).Count -ne 1) {
  Write-Warning ("Les versions actuelles ne concordent pas : " + (($pending | ForEach-Object { "$($_.Rel)=$($_.Old)" }) -join ', '))
}
if ($current -eq $Version) { throw "La version $Version est deja celle du projet." }

# 2) CHANGELOG.md
$changelogPath = Join-Path $root 'CHANGELOG.md'
$changelog = (Read-Text $changelogPath) -replace "`r`n", "`n"
$m = [regex]::Match($changelog, '(?m)^## \[Unreleased\][ \t]*\n')
if (-not $m.Success) { throw "CHANGELOG.md : section '## [Unreleased]' introuvable." }
$bodyStart = $m.Index + $m.Length
$next = [regex]::Match($changelog.Substring($bodyStart), '(?m)^## \[')
$bodyEnd = if ($next.Success) { $bodyStart + $next.Index } else { $changelog.Length }
$body = $changelog.Substring($bodyStart, $bodyEnd - $bodyStart).Trim("`n")
if ([string]::IsNullOrWhiteSpace($body)) {
  Write-Warning "La section [Unreleased] est vide : la nouvelle version n'aura aucune note dans le CHANGELOG."
  $body = '- Aucun changement notable.'
}
$date = Get-Date -Format 'yyyy-MM-dd'
$newChangelog = $changelog.Substring(0, $m.Index) +
  "## [Unreleased]`n`n## [$Version] - $date`n`n$body`n" +
  $(if ($next.Success) { "`n" + $changelog.Substring($bodyEnd) } else { '' })
$pending += @{ File = $changelogPath; Rel = 'CHANGELOG.md'; Text = $newChangelog; Old = '' }

# 3) Ecriture
Write-Host "Version : $current -> $Version" -ForegroundColor Cyan
foreach ($p in $pending) {
  if ($DryRun) { Write-Host "  [dry-run] $($p.Rel)" }
  else {
    [IO.File]::WriteAllText($p.File, $p.Text, $utf8)
    Write-Host "  modifie : $($p.Rel)"
  }
}

if ($DryRun) { Write-Host "`nDry-run : aucun fichier modifie." -ForegroundColor Yellow; return }

Write-Host @"

Etapes suivantes (relis d'abord le diff : git diff) :

  git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json CHANGELOG.md
  git commit -m "chore(release): v$Version"
  git tag v$Version
  git push origin main --follow-tags

Le push du tag v$Version declenche le workflow Release (build, signature, publication).
"@ -ForegroundColor Green
