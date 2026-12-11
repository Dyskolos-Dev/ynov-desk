# Génère les icônes et les logos de Ynov Desktop à partir du logo DA v2 :
# branding/da-v2/logo-light.svg et branding/da-v2/logo-dark.svg (seules sources).
#
# Usage (à la racine du dépôt, Windows) :
#   powershell -ExecutionPolicy Bypass -File branding/generate-icons.ps1
#
# Rendu SVG → PNG par `pnpm tauri icon` (resvg, déjà dans la CLI Tauri du projet) ; le .ico est
# assemblé avec System.Drawing (.NET). Aucune dépendance ajoutée au projet.
#
# Ce qui est produit :
# - src/lib/assets/logo/mark-light.svg, mark-dark.svg : la tuile et le « Y », sans l'ombre floue ;
#   glyph.svg : le « Y » seul, fond transparent, recadré.
# - src-tauri/icons/* : toutes les icônes Tauri depuis le logo sombre complet (avec ombre), puis
#   les petites tailles refaites sans flou : icon.ico (16/24/32 variante petite taille, 48 sans
#   ombre, 64/128/256 logo complet), 32x32.png (zone de notification et barre de titre),
#   Square30x30Logo et Square44x44Logo (variante petite taille), StoreLogo (sans ombre).
# - static/favicon.png, src/lib/assets/logo-mark.png (sans ombre), src/lib/assets/logo.png (complet).
#
# Variante petite taille : le « Y » agrandi de 20 % et des traits de 120 au lieu de 104 (sur 1024),
# sans ombre, pour rester lisible à 16–32 px (la planche 04 ne propose pas de version simplifiée).
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$da = Join-Path $root 'branding/da-v2'
$icons = Join-Path $root 'src-tauri/icons'
$assets = Join-Path $root 'src/lib/assets'
$logoAssets = Join-Path $assets 'logo'
$utf8 = New-Object System.Text.UTF8Encoding $false

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class YnovIco
{
    // Entrée .ico classique : BITMAPINFOHEADER, pixels BGRA de bas en haut, masque AND vide.
    static byte[] Dib(Bitmap img)
    {
        int s = img.Width;
        var data = img.LockBits(new Rectangle(0, 0, s, s), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var px = new byte[data.Stride * s];
        Marshal.Copy(data.Scan0, px, 0, px.Length);
        img.UnlockBits(data);
        int maskStride = ((s + 31) / 32) * 4;
        using (var ms = new MemoryStream())
        using (var w = new BinaryWriter(ms))
        {
            w.Write(40); w.Write(s); w.Write(s * 2);
            w.Write((ushort)1); w.Write((ushort)32);
            w.Write(0); w.Write(s * s * 4 + maskStride * s);
            w.Write(0); w.Write(0); w.Write(0); w.Write(0);
            for (int y = s - 1; y >= 0; y--) w.Write(px, y * s * 4, s * 4);
            w.Write(new byte[maskStride * s]);
            return ms.ToArray();
        }
    }

    // .ico : entrées BMP 32 bits sous 256 px, PNG (tel quel) à 256 px, dans l'ordre donné.
    public static void Write(string path, string[] pngPaths)
    {
        var entries = new List<byte[]>();
        var sizes = new List<int>();
        foreach (var p in pngPaths)
        {
            using (var img = new Bitmap(p))
            {
                sizes.Add(img.Width);
                entries.Add(img.Width >= 256 ? File.ReadAllBytes(p) : Dib(img));
            }
        }
        using (var fs = new FileStream(path, FileMode.Create))
        using (var w = new BinaryWriter(fs))
        {
            w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)entries.Count);
            int offset = 6 + 16 * entries.Count;
            for (int i = 0; i < entries.Count; i++)
            {
                int s = sizes[i];
                w.Write((byte)(s >= 256 ? 0 : s)); w.Write((byte)(s >= 256 ? 0 : s));
                w.Write((byte)0); w.Write((byte)0);
                w.Write((ushort)1); w.Write((ushort)32);
                w.Write(entries[i].Length); w.Write(offset);
                offset += entries[i].Length;
            }
            foreach (var e in entries) w.Write(e);
        }
    }
}
'@

function Write-Text([string]$path, [string]$text) {
	[System.IO.File]::WriteAllText($path, $text, $utf8)
}

# Remplace $pattern (regex) une seule fois dans $text, et échoue s'il est absent : les SVG de la DA
# ont changé de forme, le script est à revoir.
function Edit-Once([string]$text, [string]$pattern, [string]$replacement) {
	$re = New-Object System.Text.RegularExpressions.Regex ('(?s)' + $pattern)
	if (-not $re.IsMatch($text)) { throw "Motif introuvable dans le SVG : $pattern" }
	return $re.Replace($text, $replacement, 1)
}

# Logo sans ombre : retire le groupe flouté (copie décalée du glyphe) et les définitions inutilisées.
function Remove-Shadow([string]$svg) {
	$svg = Edit-Once $svg '<g filter="url\(#\w+\)">.*?</circle></g>' ''
	$svg = Edit-Once $svg '<filter id="\w+".*?</filter>' ''
	# Dégradé de reflet déclaré mais jamais utilisé.
	return Edit-Once $svg '<linearGradient id="\wg"[^>]*>.*?</linearGradient>' ''
}

# Rend un SVG en PNG carrés aux tailles données, dans $dir ("<n>x<n>.png").
function Render-Svg([string]$svg, [string]$dir, [int[]]$sizes) {
	New-Item -ItemType Directory -Force $dir | Out-Null
	$cliArgs = @('tauri', 'icon', $svg, '-o', $dir)
	foreach ($s in $sizes) { $cliArgs += @('-p', "$s") }
	& pnpm @cliArgs | Out-Null
	if ($LASTEXITCODE -ne 0) { throw "pnpm tauri icon $svg failed ($LASTEXITCODE)" }
}

$light = Join-Path $da 'logo-light.svg'
$dark = Join-Path $da 'logo-dark.svg'
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("ynov-icons-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $tmp | Out-Null

Push-Location $root
try {
	# 1. Logos de l'interface (SVG) : marques claire et sombre sans ombre, glyphe seul.
	New-Item -ItemType Directory -Force $logoAssets | Out-Null
	$markLight = Remove-Shadow ([System.IO.File]::ReadAllText($light))
	$markDark = Remove-Shadow ([System.IO.File]::ReadAllText($dark))
	Write-Text (Join-Path $logoAssets 'mark-light.svg') $markLight
	Write-Text (Join-Path $logoAssets 'mark-dark.svg') $markDark
	# Glyphe : sans tuile ni son dégradé, recadré sur le « Y » (x 230..794, y 160..850 une fois
	# décalé de -14) avec la même marge partout ; identifiants préfixés « g » pour ne pas
	# entrer en conflit avec ceux de mark-dark.svg dans une même page.
	$glyph = Edit-Once $markDark '<defs><linearGradient id="bbg".*?</defs><rect [^>]*></rect>' ''
	$glyph = Edit-Once $glyph 'width="1024" height="1024" viewBox="0 0 1024 1024"' 'width="690" height="690" viewBox="167 160 690 690"'
	$glyph = $glyph -replace 'id="b', 'id="g' -replace 'url\(#b', 'url(#g'
	Write-Text (Join-Path $logoAssets 'glyph.svg') $glyph

	# Variante petite taille (fichier temporaire) : « Y » agrandi de 20 % autour de son centre
	# (512, 505) et traits plus épais.
	$small = Edit-Once $markDark '<g transform="translate\(0 -14\)">' '<g transform="translate(512 505) scale(1.2) translate(-512 -519)">'
	$small = $small -replace 'stroke-width="104"', 'stroke-width="120"'
	$smallPath = Join-Path $tmp 'small.svg'
	Write-Text $smallPath $small
	$markDarkPath = Join-Path $logoAssets 'mark-dark.svg'

	# 2. Toutes les icônes Tauri depuis le logo sombre complet.
	pnpm tauri icon $dark
	if ($LASTEXITCODE -ne 0) { throw "pnpm tauri icon failed ($LASTEXITCODE)" }
	# L'application ne vise que Windows : pas d'icônes Android ni iOS.
	foreach ($mobile in 'android', 'ios') {
		$dir = Join-Path $icons $mobile
		if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
	}

	# 3. Rendus intermédiaires : variante petite taille, marque sans ombre, logo complet.
	$smallDir = Join-Path $tmp 'small'
	$markDir = Join-Path $tmp 'mark'
	$fullDir = Join-Path $tmp 'full'
	Render-Svg $smallPath $smallDir @(16, 24, 30, 32, 44, 64)
	Render-Svg $markDarkPath $markDir @(48, 50, 128)
	Render-Svg $dark $fullDir @(64, 128, 256)

	# 4. icon.ico (application, installeur, raccourcis) et petites icônes sans flou.
	$ico = @(
		(Join-Path $smallDir '16x16.png'), (Join-Path $smallDir '24x24.png'), (Join-Path $smallDir '32x32.png'),
		(Join-Path $markDir '48x48.png'),
		(Join-Path $fullDir '64x64.png'), (Join-Path $fullDir '128x128.png'), (Join-Path $fullDir '256x256.png')
	)
	[YnovIco]::Write((Join-Path $icons 'icon.ico'), $ico)
	Copy-Item -Force (Join-Path $smallDir '32x32.png') (Join-Path $icons '32x32.png')
	Copy-Item -Force (Join-Path $smallDir '30x30.png') (Join-Path $icons 'Square30x30Logo.png')
	Copy-Item -Force (Join-Path $smallDir '44x44.png') (Join-Path $icons 'Square44x44Logo.png')
	Copy-Item -Force (Join-Path $markDir '50x50.png') (Join-Path $icons 'StoreLogo.png')

	# 5. Favicon et logos PNG de l'interface.
	Copy-Item -Force (Join-Path $smallDir '64x64.png') (Join-Path $root 'static/favicon.png')
	Copy-Item -Force (Join-Path $markDir '128x128.png') (Join-Path $assets 'logo-mark.png')
	Copy-Item -Force (Join-Path $fullDir '256x256.png') (Join-Path $assets 'logo.png')
} finally {
	Pop-Location
	Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

Write-Host 'Icons generated.'
