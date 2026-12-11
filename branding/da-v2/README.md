# Direction artistique v2 — Ynov Desktop

Source : planches fournies par l'auteur (« DA Ynov Desktop.html », décembre 2026), extraites ici en pages autonomes. Ouvre-les dans un navigateur (les polices viennent de Google Fonts ; l'app, elle, doit embarquer ses polices).

| Fichier                                  | Contenu                                                                                                             |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `01-icone-claire.html`, `logo-light.svg` | Icône de l'app, thème clair (1024 × 1024, coins rx 230)                                                             |
| `02-icone-sombre.html`, `logo-dark.svg`  | Icône de l'app, thème sombre                                                                                        |
| `03-signature.html`                      | Logo + nom « Ynov Desktop » (signature horizontale)                                                                 |
| `04-petites-tailles.html`                | Rendu du logo aux petites tailles (16 → 64 px)                                                                      |
| `05-regles-de-design.html`               | **Règles** : palette, typographies, formes                                                                          |
| `06`/`07-site-pc-*.html`                 | Site web de l'app, PC, clair / sombre (dont une maquette de l'app : barre latérale, « Aujourd'hui »)                |
| `08`/`09-site-mobile-*.html`             | Site web, téléphone, clair / sombre                                                                                 |
| [`TOKENS.md`](TOKENS.md)                 | **Dans l'app** : jetons de design (`src/app.css`), utilitaires, couleur par rubrique, recettes et composants du kit |

## Règles (résumé de `05-regles-de-design.html`)

- **Palette** : Vert `#34C759`, Turquoise `#00C2C7`, Bleu `#0A84FF`, Indigo `#6C5CF5`, Violet `#C44FE0`, Rose `#FF375F`, Orange `#FF9500`, Encre `#1D1D1F`, Gris `#6E6E73`, Fond `#F5F5F7`.
- **Dégradé du logo** : `linear-gradient(90deg, #34C759 0%, #00C2C7 24%, #0A84FF 50%, #6C5CF5 70%, #C44FE0 86%, #FF375F 100%)`. Il sert d'**accent, jamais de fond** (barres fines, texte en dégradé d'un titre, anneau de progression…).
- **Typographies** : titres en **Outfit Semibold** (600, interlettrage serré : −0,02 à −0,04 em) ; tout le reste en **Inter** (400/500/600). Esprit Apple : lisible, neutre.
- **Formes** : tout est arrondi (cartes 18 à 32 px, éléments de liste 12 px, pastilles d'icône 8 px), **boutons en pilule** (`border-radius: 999px`, hauteur 44–48 px pour les principaux). Un **halo coloré doux** sous les éléments importants (ex. `0 10px 24px #0A84FF4D`).
- **Couleurs d'interface** (variables du site) :
    - clair : fond `#F5F5F7`, carte `#FFFFFF`, encre `#1D1D1F`, texte secondaire `#6E6E73`, trait `#D2D2D7`, puce/surface douce `#ECECEF` ;
    - sombre : fond `#000000`, carte `#1C1C1E`, encre `#F5F5F7`, secondaire `#A1A1A6`, trait `#38383A`, surface douce `#2C2C2E`.
    - Bouton principal : `#0071E3` (texte blanc) avec halo bleu ; bouton secondaire : fond carte + trait.
- **Barre latérale** (maquette de l'app sur le site) : éléments 15 px, padding 10 × 12, rayon 12 ; chaque rubrique a une **pastille d'icône carrée arrondie (rayon 8) de sa couleur** (Aujourd'hui orange, Moodle vert, Hyperplanning bleu, Calendrier violet, Notes rose…) ; l'élément actif est une carte blanche avec ombre légère.
- **Cartes de cours** : carte 18 px de rayon, barre verticale colorée de 6 px à gauche, titre 16 px semibold, détail 14 px secondaire.
