# Génère les icônes de Ynov Desktop à partir de branding/logo-source.png.
# Usage (à la racine du dépôt) : powershell -ExecutionPolicy Bypass -File branding/generate-icons.ps1
# Windows uniquement : PowerShell 5.1 + System.Drawing (.NET), aucune dépendance du projet.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$branding = Join-Path $root 'branding'
$icons = Join-Path $root 'src-tauri/icons'
$assets = Join-Path $root 'src/lib/assets'

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class YnovLogo
{
    // Géométrie du logo dans logo-source.png (1536×1024), mesurée sur l'image.
    const float TileX = 340f, TileY = 80f, TileW = 855f, TileH = 830f, TileR = 180f;
    // Zone où l'anneau dépasse de la tuile.
    static readonly Rectangle RingBox = new Rectangle(285, 430, 1030, 400);
    // Carré recadré autour de la tuile et de l'anneau (le haut dépasse l'image : transparent).
    static readonly RectangleF Crop = new RectangleF(280f, -25.5f, 1040f, 1040f);
    // Mot « ynov » (x 426..1126, y 235..470) et sa lettre « y » seule, dans l'image source.
    static readonly Rectangle Word = new Rectangle(420, 228, 712, 248);
    static readonly Rectangle Monogram = new Rectangle(420, 228, 186, 248);

    static GraphicsPath RoundRect(float x, float y, float w, float h, float r)
    {
        var p = new GraphicsPath();
        float d = 2 * r;
        p.AddArc(x, y, d, d, 180, 90);
        p.AddArc(x + w - d, y, d, d, 270, 90);
        p.AddArc(x + w - d, y + h - d, d, d, 0, 90);
        p.AddArc(x, y + h - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }

    static byte[] Pixels(Bitmap b)
    {
        var data = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var buf = new byte[data.Stride * b.Height];
        Marshal.Copy(data.Scan0, buf, 0, buf.Length);
        b.UnlockBits(data);
        return buf;
    }

    static Bitmap FromPixels(byte[] buf, int w, int h)
    {
        var b = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        var data = b.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(buf, 0, data.Scan0, buf.Length);
        b.UnlockBits(data);
        return b;
    }

    // Masque anti-crénelé (0..255) d'un tracé, à la taille donnée.
    static byte[] Mask(GraphicsPath path, int w, int h)
    {
        using (var m = new Bitmap(w, h, PixelFormat.Format32bppArgb))
        {
            using (var g = Graphics.FromImage(m))
            {
                g.Clear(Color.Black);
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.FillPath(Brushes.White, path);
            }
            var px = Pixels(m);
            var res = new byte[w * h];
            for (int i = 0; i < res.Length; i++) res[i] = px[i * 4 + 2];
            return res;
        }
    }

    static Bitmap Scale(Bitmap src, RectangleF from, int size)
    {
        var dst = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(dst))
        {
            g.Clear(Color.Transparent);
            g.CompositingMode = CompositingMode.SourceOver;
            g.CompositingQuality = CompositingQuality.HighQuality;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            using (var attr = new ImageAttributes())
            {
                attr.SetWrapMode(WrapMode.Clamp, Color.Transparent);
                g.DrawImage(src, new Rectangle(0, 0, size, size), from.X, from.Y, from.Width, from.Height, GraphicsUnit.Pixel, attr);
            }
        }
        return dst;
    }

    public static Bitmap Resize(Bitmap src, int size)
    {
        return Scale(src, new RectangleF(0, 0, src.Width, src.Height), size);
    }

    // Logo complet : la tuile (opaque, masquée par sa forme arrondie) et l'anneau (masqué par
    // sa luminosité, seulement hors de la tuile) ; le fond noir et le halo deviennent transparents.
    public static Bitmap Master(string sourcePath, int size)
    {
        using (var src = new Bitmap(sourcePath))
        {
            int w = src.Width, h = src.Height;
            var px = Pixels(src);
            byte[] tile;
            using (var path = RoundRect(TileX, TileY, TileW, TileH, TileR)) tile = Mask(path, w, h);
            var outPx = new byte[px.Length];
            for (int y = 0; y < h; y++)
            {
                for (int x = 0; x < w; x++)
                {
                    int i = y * w + x, o = i * 4;
                    float b = px[o], gg = px[o + 1], r = px[o + 2];
                    float a = tile[i] / 255f;
                    if (a < 1f && RingBox.Contains(x, y))
                    {
                        // Anneau : bleu ≥ 220 environ, halo autour ≤ 100.
                        float ring = Math.Max(0f, Math.Min(1f, (b - 105f) / 110f));
                        if (ring > a)
                        {
                            // Bords de l'anneau : on tire la couleur vers celle de l'anneau.
                            float k = ring;
                            b = b * k + 248f * (1 - k);
                            gg = gg * k + 70f * (1 - k);
                            r = r * k + 150f * (1 - k);
                            a = ring;
                        }
                    }
                    outPx[o] = (byte)b;
                    outPx[o + 1] = (byte)gg;
                    outPx[o + 2] = (byte)r;
                    outPx[o + 3] = (byte)Math.Round(a * 255f);
                }
            }
            using (var cut = FromPixels(outPx, w, h)) return Scale(cut, Crop, size);
        }
    }

    // Variante simplifiée pour les petites tailles : la tuile sombre à bord violet et, en grand,
    // le mot « ynov » (32 et 48 px) ou son seul « y » (16 et 24 px), sans tableau de bord ni anneau.
    public static Bitmap Small(string sourcePath, int size, bool monogram)
    {
        var glyph = monogram ? Monogram : Word;
        using (var src = new Bitmap(sourcePath))
        {
            // Lettres en blanc, opacité tirée de leur luminosité sur le fond sombre de la tuile ;
            // le haut de « — DESK — », sous le mot, est effacé.
            var word = new Bitmap(glyph.Width, glyph.Height, PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(word)) g.DrawImage(src, new Rectangle(0, 0, glyph.Width, glyph.Height), glyph, GraphicsUnit.Pixel);
            var wp = Pixels(word);
            for (int i = 0; i < wp.Length; i += 4)
            {
                int px = glyph.X + (i / 4) % glyph.Width, py = glyph.Y + (i / 4) / glyph.Width;
                float lum = Math.Min(wp[i], Math.Min(wp[i + 1], wp[i + 2]));
                float a = Math.Max(0f, Math.Min(1f, (lum - 60f) / 150f));
                if (px >= 540 && py >= 420) a = 0f;
                wp[i] = wp[i + 1] = wp[i + 2] = 255;
                wp[i + 3] = (byte)Math.Round(a * 255f);
            }
            word.Dispose();
            word = FromPixels(wp, glyph.Width, glyph.Height);

            var dst = new Bitmap(size, size, PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(dst))
            {
                g.Clear(Color.Transparent);
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.CompositingQuality = CompositingQuality.HighQuality;
                float s = size / 1024f;
                float border = 44f * s, inset = 24f * s;
                float x = inset, y = inset, side = size - 2 * inset, radius = 220f * s;
                using (var outer = RoundRect(x, y, side, side, radius))
                using (var rim = new LinearGradientBrush(new PointF(0, y), new PointF(0, y + side), Color.FromArgb(166, 100, 255), Color.FromArgb(98, 36, 232)))
                    { rim.WrapMode = WrapMode.TileFlipXY; g.FillPath(rim, outer); }
                float ix = x + border, iy = y + border, iside = side - 2 * border;
                using (var inner = RoundRect(ix, iy, iside, iside, radius - border))
                using (var fill = new LinearGradientBrush(new PointF(0, iy), new PointF(0, iy + iside), Color.FromArgb(36, 28, 56), Color.FromArgb(10, 7, 22)))
                    { fill.WrapMode = WrapMode.TileFlipXY; g.FillPath(fill, inner); }
                // Lettres centrées, au plus 86 % de la largeur et 74 % de la hauteur intérieures.
                float k = Math.Min(iside * 0.86f / glyph.Width, iside * 0.74f / glyph.Height);
                float ww = glyph.Width * k, wh = glyph.Height * k;
                g.DrawImage(word, new RectangleF((size - ww) / 2f, (size - wh) / 2f, ww, wh));
            }
            word.Dispose();
            return dst;
        }
    }

    // Entrée .ico classique : BITMAPINFOHEADER, pixels BGRA de bas en haut, masque AND vide.
    static byte[] Dib(Bitmap img)
    {
        int s = img.Width;
        var px = Pixels(img);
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

    // .ico : entrées BMP 32 bits sous 256 px, PNG à 256 px, dans l'ordre donné.
    public static void WriteIco(string path, Bitmap[] images)
    {
        var pngs = new List<byte[]>();
        foreach (var img in images)
        {
            if (img.Width >= 256)
            {
                using (var ms = new MemoryStream()) { img.Save(ms, ImageFormat.Png); pngs.Add(ms.ToArray()); }
            }
            else pngs.Add(Dib(img));
        }
        using (var fs = new FileStream(path, FileMode.Create))
        using (var w = new BinaryWriter(fs))
        {
            w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)images.Length);
            int offset = 6 + 16 * images.Length;
            for (int i = 0; i < images.Length; i++)
            {
                int s = images[i].Width;
                w.Write((byte)(s >= 256 ? 0 : s)); w.Write((byte)(s >= 256 ? 0 : s));
                w.Write((byte)0); w.Write((byte)0);
                w.Write((ushort)1); w.Write((ushort)32);
                w.Write(pngs[i].Length); w.Write(offset);
                offset += pngs[i].Length;
            }
            foreach (var p in pngs) w.Write(p);
        }
    }
}
'@

function Save-Png([System.Drawing.Bitmap]$img, [string]$path) {
	$img.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

$source = Join-Path $branding 'logo-source.png'
$masterPath = Join-Path $branding 'icon-master.png'
$smallPath = Join-Path $branding 'icon-small.png'
$monoPath = Join-Path $branding 'icon-small-y.png'

# 1. Les trois maîtres carrés 1024×1024 à fond transparent.
$master = [YnovLogo]::Master($source, 1024)
Save-Png $master $masterPath
$small = [YnovLogo]::Small($source, 1024, $false)
Save-Png $small $smallPath
$mono = [YnovLogo]::Small($source, 1024, $true)
Save-Png $mono $monoPath

# 2. Toutes les icônes Tauri depuis le logo complet.
Push-Location $root
try {
	pnpm tauri icon $masterPath
	if ($LASTEXITCODE -ne 0) { throw "pnpm tauri icon failed ($LASTEXITCODE)" }
} finally { Pop-Location }
# L'application ne vise que Windows : pas d'icônes Android ni iOS.
foreach ($mobile in 'android', 'ios') {
	$dir = Join-Path $icons $mobile
	if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
}

# 3. Petites tailles depuis les variantes simplifiées : entrées 16/24 (« y ») et 32/48 (« ynov »)
#    de icon.ico, 32x32.png et les logos Store de 30 et 44 px ; 64 et 256 gardent le logo complet.
$ico = @(16, 24 | ForEach-Object { [YnovLogo]::Resize($mono, $_) }) +
	@(32, 48 | ForEach-Object { [YnovLogo]::Resize($small, $_) }) +
	@(64, 256 | ForEach-Object { [YnovLogo]::Resize($master, $_) })
[YnovLogo]::WriteIco((Join-Path $icons 'icon.ico'), $ico)
Save-Png ([YnovLogo]::Resize($small, 32)) (Join-Path $icons '32x32.png')
Save-Png ([YnovLogo]::Resize($small, 30)) (Join-Path $icons 'Square30x30Logo.png')
Save-Png ([YnovLogo]::Resize($small, 44)) (Join-Path $icons 'Square44x44Logo.png')

# 4. Favicon et logos de l'interface.
Save-Png ([YnovLogo]::Resize($small, 64)) (Join-Path $root 'static/favicon.png')
New-Item -ItemType Directory -Force $assets | Out-Null
Save-Png ([YnovLogo]::Resize($small, 128)) (Join-Path $assets 'logo-mark.png')
Save-Png ([YnovLogo]::Resize($master, 256)) (Join-Path $assets 'logo.png')

Write-Host 'Icons generated.'
