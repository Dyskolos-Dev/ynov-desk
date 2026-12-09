//! Pastille de la barre des tâches : un disque rouge portant le nombre de messages non lus
//! (« 3 », « 9+ »), dessiné ici en RGBA pour l'icône superposée de Windows
//! (`Window::set_overlay_icon`). Aucune police n'est chargée : les chiffres viennent d'une
//! petite matrice 5 × 7 agrandie et lissée (suréchantillonnage), nette de 16 à 64 pixels.

// Hors de Windows, la barre des tâches a un vrai compteur (`set_badge_count`) : rien n'est dessiné.
#![cfg_attr(not(windows), allow(dead_code))]

/// Largeur d'un caractère de la matrice (unités).
const GLYPH_WIDTH: usize = 5;
/// Hauteur d'un caractère de la matrice (unités).
const GLYPH_HEIGHT: usize = 7;
/// Espace entre deux caractères (unités).
const GLYPH_GAP: usize = 1;
/// Épaississement des traits, de chaque côté (fraction d'unité) : plus lisible en 16 px.
const BOLD: f64 = 0.14;
/// Hauteur maximale du texte, en fraction du diamètre.
const TEXT_HEIGHT: f64 = 0.6;
/// Largeur maximale du texte, en fraction du diamètre.
const TEXT_WIDTH: f64 = 0.74;
/// Échantillons par pixel et par axe (lissage).
const SAMPLES: u32 = 4;

/// Rouge « critique » de Windows 11 (#C42B1C) : contraste de 5,9:1 avec le blanc.
const BADGE_RGB: [f64; 3] = [196.0, 43.0, 28.0];
const TEXT_RGB: [f64; 3] = [255.0, 255.0, 255.0];

/// Taille de l'icône superposée (pixels physiques) pour un facteur d'échelle : 16 px à 100 %
/// (petite icône de Windows), 24 px à 150 %, 32 px à 200 %.
pub fn icon_size(scale_factor: f64) -> u32 {
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return 16;
    }
    // Borné juste avant : la conversion ne peut pas déborder.
    (16.0 * scale_factor).round().clamp(16.0, 64.0) as u32
}

/// Matrice d'un caractère : 7 lignes de 5 bits, le bit 4 à gauche. `None` : caractère non
/// dessiné (ignoré).
fn glyph(c: char) -> Option<[u8; GLYPH_HEIGHT]> {
    Some(match c {
        '0' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        _ => return None,
    })
}

/// Texte mis en place dans le disque : matrices et position (pixels).
struct Layout {
    glyphs: Vec<[u8; GLYPH_HEIGHT]>,
    /// Pixels par unité de matrice.
    scale: f64,
    x0: f64,
    y0: f64,
}

impl Layout {
    fn new(label: &str, size: f64) -> Option<Self> {
        let glyphs: Vec<_> = label.chars().filter_map(glyph).collect();
        if glyphs.is_empty() {
            return None;
        }
        let count = glyphs.len();
        let units_wide = (count * GLYPH_WIDTH + (count - 1) * GLYPH_GAP) as f64;
        let units_high = GLYPH_HEIGHT as f64;
        let scale = (size * TEXT_HEIGHT / units_high).min(size * TEXT_WIDTH / units_wide);
        Some(Self {
            x0: (size - units_wide * scale) / 2.0,
            y0: (size - units_high * scale) / 2.0,
            glyphs,
            scale,
        })
    }

    /// Case `(column, row)` de la matrice du texte allumée (colonnes de tous les caractères
    /// bout à bout, espaces compris).
    fn cell(&self, column: i64, row: i64) -> bool {
        if column < 0 || row < 0 || row >= GLYPH_HEIGHT as i64 {
            return false;
        }
        let pitch = (GLYPH_WIDTH + GLYPH_GAP) as i64;
        let (index, x) = (column / pitch, column % pitch);
        if x >= GLYPH_WIDTH as i64 {
            return false;
        }
        let Some(rows) = usize::try_from(index)
            .ok()
            .and_then(|index| self.glyphs.get(index))
        else {
            return false;
        };
        rows[row as usize] & (1 << (GLYPH_WIDTH as i64 - 1 - x)) != 0
    }

    /// Point `(x, y)` (pixels) couvert par le texte, traits épaissis de [`BOLD`].
    fn covers(&self, x: f64, y: f64) -> bool {
        let fx = (x - self.x0) / self.scale;
        let fy = (y - self.y0) / self.scale;
        let (column, row) = (fx.floor(), fy.floor());
        let (dx, dy) = (fx - column, fy - row);
        let (column, row) = (column as i64, row as i64);
        self.cell(column, row)
            || (dx < BOLD && self.cell(column - 1, row))
            || (dx > 1.0 - BOLD && self.cell(column + 1, row))
            || (dy < BOLD && self.cell(column, row - 1))
            || (dy > 1.0 - BOLD && self.cell(column, row + 1))
    }
}

/// Image RGBA (non prémultipliée) de `size` × `size` pixels : disque rouge, `label` en blanc
/// au centre, coins transparents. Les caractères autres que `0-9` et `+` sont ignorés.
pub fn render(label: &str, size: u32) -> Vec<u8> {
    let side = f64::from(size);
    let radius = side / 2.0;
    let layout = Layout::new(label, side);
    let samples = f64::from(SAMPLES * SAMPLES);
    let mut rgba = Vec::with_capacity((size as usize).pow(2) * 4);
    for py in 0..size {
        for px in 0..size {
            let (mut disc, mut text) = (0u32, 0u32);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(SAMPLES);
                    let y = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(SAMPLES);
                    if (x - radius).powi(2) + (y - radius).powi(2) > radius * radius {
                        continue;
                    }
                    disc += 1;
                    if layout.as_ref().is_some_and(|layout| layout.covers(x, y)) {
                        text += 1;
                    }
                }
            }
            let ink = if disc == 0 {
                0.0
            } else {
                f64::from(text) / f64::from(disc)
            };
            for channel in 0..3 {
                let value = BADGE_RGB[channel] + (TEXT_RGB[channel] - BADGE_RGB[channel]) * ink;
                rgba.push(value.round() as u8);
            }
            rgba.push((f64::from(disc) / samples * 255.0).round() as u8);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * size + x) * 4) as usize;
        image[at..at + 4].try_into().unwrap()
    }

    fn is_white(pixel: [u8; 4]) -> bool {
        pixel[0] > 200 && pixel[1] > 200 && pixel[2] > 200 && pixel[3] == 255
    }

    #[test]
    fn icon_size_follows_the_display_scale() {
        assert_eq!(icon_size(1.0), 16);
        assert_eq!(icon_size(1.25), 20);
        assert_eq!(icon_size(1.5), 24);
        assert_eq!(icon_size(2.0), 32);
        assert_eq!(icon_size(10.0), 64);
        for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(icon_size(invalid), 16, "{invalid}");
        }
    }

    #[test]
    fn every_badge_character_has_a_glyph() {
        for c in "0123456789+".chars() {
            let rows = glyph(c).unwrap();
            assert!(rows.iter().any(|row| *row != 0), "{c}");
            assert!(rows.iter().all(|row| *row < 1 << GLYPH_WIDTH), "{c}");
        }
        assert_eq!(glyph('a'), None);
        assert_eq!(glyph(' '), None);
    }

    #[test]
    fn badge_is_a_red_disc_with_transparent_corners() {
        for size in [16, 20, 24, 32, 64] {
            let image = render("", size);
            assert_eq!(image.len(), (size * size * 4) as usize);
            for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
                assert_eq!(pixel(&image, size, x, y)[3], 0, "{size} px, coin {x},{y}");
            }
            assert_eq!(
                pixel(&image, size, size / 2, size / 2),
                [196, 43, 28, 255],
                "{size} px"
            );
        }
    }

    #[test]
    fn label_is_drawn_in_white_inside_the_disc() {
        let size = 32;
        let one = render("1", size);
        // Le jambage du « 1 » passe au centre.
        assert!(is_white(pixel(&one, size, size / 2, size / 2)));
        // Rien de blanc hors du disque, ni sur ses bords.
        for y in 0..size {
            for x in [0, 1, size - 2, size - 1] {
                assert!(!is_white(pixel(&one, size, x, y)), "{x},{y}");
            }
        }

        // « 9+ » tient dans le disque, même en 16 px, et diffère de « 9 ».
        for size in [16, 24] {
            let nine = render("9", size);
            let nine_plus = render("9+", size);
            assert_ne!(nine, nine_plus);
            let white = |image: &[u8]| {
                (0..size)
                    .flat_map(|y| (0..size).map(move |x| (x, y)))
                    .filter(|&(x, y)| pixel(image, size, x, y)[0] > 230)
                    .count()
            };
            assert!(white(&nine) > 0 && white(&nine_plus) > 0, "{size} px");
        }
    }

    #[test]
    fn unknown_characters_are_ignored() {
        assert_eq!(render("3", 24), render("3 x", 24));
        assert_eq!(render("", 24), render("abc", 24));
    }
}
