# Jetons de design v2 — mode d'emploi

Les jetons de la direction artistique v2 sont définis dans `src/app.css` et exposés comme utilitaires Tailwind ; le kit `src/lib/components/ui/` les applique déjà. Ce document dit **quoi utiliser où**, pour que chaque écran restylé suive la DA de la même façon. Les règles d'origine sont dans [README.md](README.md) et `05-regles-de-design.html`.

## Couleurs d'interface

Elles changent seules avec le thème (classe `.dark` sur `<html>`) : n'écrivez jamais un hex dans un écran.

| Utilitaire             | Clair     | Sombre    | Usage                                                   |
| ---------------------- | --------- | --------- | ------------------------------------------------------- |
| `bg-background`        | `#F5F5F7` | `#000000` | fond de la fenêtre                                      |
| `bg-surface`           | `#FFFFFF` | `#1C1C1E` | cartes                                                  |
| `bg-surface-raised`    | `#FFFFFF` | `#1C1C1E` | popovers, dialogues, notifications (+ `shadow-overlay`) |
| `bg-surface-muted`     | `#F5F5F7` | `#2C2C2E` | encart dans une carte (« surface douce »)               |
| `bg-surface-hover`     | `#ECECEF` | `#3A3A3C` | survol d'une ligne, puce neutre, piste                  |
| `bg-sidebar`           | `#F1F1F5` | `#111113` | barre latérale                                          |
| `text-foreground`      | `#1D1D1F` | `#F5F5F7` | texte (« encre »)                                       |
| `text-muted`           | `#6E6E73` | `#A1A1A6` | texte secondaire                                        |
| `border-border`        | `#E3E3E8` | `#38383A` | filets, séparateurs (`divide-border`)                   |
| `border-border-strong` | `#D2D2D7` | `#48484A` | « trait » : bouton secondaire, champs                   |

États : `success` (vert), `warning` (orange), `danger` (rose), `info` (bleu), chacun avec `-soft` (fond doux) et `-soft-foreground` (son texte) pour une puce ; `text-danger` pour un message d'erreur.

## Couleur d'accent

Choisie dans Paramètres → Apparence : Vert, Turquoise, **Bleu (défaut)**, Indigo, Violet, Rose, Orange (attribut `data-accent`).

- `bg-primary` / `text-primary-foreground` : bouton principal, sélection, élément actif. En clair, une version foncée de la couleur (bleu `#0071E3`) qui porte un texte blanc ; en sombre, la couleur vive.
- `text-primary` : liens et texte coloré (lisible sur une carte dans les deux thèmes).
- `bg-primary-soft` / `text-primary-soft-foreground` : fond doux teinté et son texte (badge, ligne sélectionnée).
- `bg-accent`, `text-accent` : la couleur exacte de la palette (`#0A84FF`…), pour le graphique seulement (barre de progression, pastille, point) — jamais pour un petit texte.
- `ring-ring` / `outline-ring` : anneau de focus (déjà global sur `:focus-visible`).

## Les sept couleurs de la DA

`brand-green` `#34C759`, `brand-turquoise` `#00C2C7`, `brand-blue` `#0A84FF`, `brand-indigo` `#6C5CF5`, `brand-violet` `#C44FE0`, `brand-rose` `#FF375F`, `brand-orange` `#FF9500` (plus `brand-ink`, `brand-gray`), avec toutes les variantes Tailwind : `bg-brand-rose`, `text-brand-green`, `bg-brand-blue/12`…

**Une couleur par rubrique**, la même partout (pastille de la barre latérale, en-tête de page, cartes qui y mènent) :

| Rubrique                       | Couleur     | Source                         |
| ------------------------------ | ----------- | ------------------------------ |
| Accueil (« Aujourd'hui »)      | `orange`    | maquette du site               |
| Cours (Moodle)                 | `green`     | maquette du site               |
| Devoirs                        | `turquoise` | proposition                    |
| Calendrier                     | `violet`    | maquette du site               |
| Notes                          | `rose`      | maquette du site               |
| Emploi du temps, Hyperplanning | `blue`      | maquette du site               |
| Extranet                       | `indigo`    | proposition                    |
| Messagerie, Teams, OneDrive    | `blue`      | proposition (outils Microsoft) |
| Paramètres                     | `gray`      | proposition                    |

Elles sont vives : pas de petit texte de ces couleurs sur fond clair (contraste ≈ 2:1 pour le vert, le turquoise et l'orange). Pour du texte, prendre `text-primary`, `text-success`… ou un `-soft-foreground`.

## Typographie

- `font-display` (Outfit) pour les titres : titre de page `font-display text-title font-semibold` (28 px), grand chiffre ou titre de héros en `font-display … tracking-tight`. Interlettrage serré : `text-title` l'inclut, sinon `tracking-tight`.
- `font-sans` (Inter) pour tout le reste ; c'est la police du `body`.
- Échelle : `text-title` 28 px, `text-heading` 16 px (titre de carte), `text-sm` 14 px (courant), `text-caption` 13 px (secondaire), `text-xs` 12 px, `text-label` 11 px avec `eyebrow` (petites capitales).
- Nombres (notes, heures, compteurs) : `tabular-nums` (Inter et Outfit ont des chiffres tabulaires).

Les polices sont embarquées (`src/lib/assets/fonts/`, licence OFL) : aucune requête réseau.

## Formes

| Utilitaire        | Rayon  | Usage                                                  |
| ----------------- | ------ | ------------------------------------------------------ |
| `rounded-chip`    | 8 px   | pastille d'icône (24 px)                               |
| `rounded-control` | 12 px  | champ, élément de liste, rubrique de la barre latérale |
| `rounded-card`    | 18 px  | carte (cours, liste, notification)                     |
| `rounded-card-lg` | 24 px  | dialogue, grande carte                                 |
| `rounded-card-xl` | 32 px  | carte mise en avant (héros)                            |
| `rounded-pill`    | pilule | bouton, contrôle segmenté, puce, barre de progression  |

## Ombres et halo

- `shadow-card` : carte au repos (pas de bordure : `rounded-card bg-surface shadow-card`).
- `shadow-raised` : survol d'une carte cliquable (`card-interactive` le fait), grande carte.
- `shadow-overlay` : popover, dialogue, notification (+ `ring-1 ring-black/5 dark:ring-white/10`).
- `shadow-xs` : petit contrôle (bouton secondaire).
- **Halo** coloré doux sous l'élément important d'un écran (un seul) : `shadow-halo` (couleur d'accent, mesure de la DA `0 10px 24px` à 30 %), `shadow-halo-sm` (bouton courant ; déjà sur `Button` principal), `shadow-halo-<couleur>` pour une couleur de la DA (`shadow-halo-orange`…).

## Dégradé du logo

`bg-gradient-brand` (fond) et `text-gradient-brand` (texte). C'est un **accent, jamais un fond** : barre fine de 4 à 6 px (`h-1.5 rounded-pill bg-gradient-brand`), un mot d'un grand titre, une étiquette, `ProgressBar gradient`. Jamais derrière du texte, jamais sur une carte entière.

## Recettes

- **Pastille d'icône d'une rubrique** : `<IconChip icon={BookOpen} color="green" variant="solid" size="sm" />` (barre latérale : 24 px, rayon 8, icône blanche) ; `variant="soft"` (fond teinté à 12 %) dans une carte ou un en-tête ; `size="xl"` pour une carte de présentation.
- **Titre de carte avec pastille** : `<Card title="Cours" icon={BookOpen} iconColor="green">`.
- **Carte de cours / d'événement** : `rounded-card bg-surface shadow-card p-4` avec une barre verticale de 6 px à gauche, `w-1.5 self-stretch rounded-pill bg-brand-blue` (couleur du cours ou de la rubrique), titre `text-[15px] font-semibold` ou `text-heading`, détail `text-sm text-muted`.
- **Rubrique active de la barre latérale** : `rounded-control bg-surface px-3 py-2.5 text-[15px] font-semibold shadow-card` ; inactive : `font-medium hover:bg-surface-hover`.
- **Barre d'accent** sous un titre de section : `<div class="h-1.5 w-16 rounded-pill bg-gradient-brand"></div>`.
- **Élément mis en avant** (prochain cours, bouton Télécharger) : `shadow-halo` ou `shadow-halo-<couleur>`.

## Kit (`#lib/components/ui/index.js`)

`Button` (pilule : `primary` avec halo, `secondary`, `ghost`, `danger` ; tailles `sm`, `md`, `lg` 44 px, `icon`), `Card` (`icon`, `iconColor`, `actions`, `padded`, `interactive`), `Badge` (puce douce), `IconChip`, `Segmented` (pilule façon iOS), `Switch`, `TextField`, `SearchInput`, `Select` (liste native), `Dialog` (rayon 24), `EmptyState`, `ErrorState`, `ProgressBar` (`gradient`), `Skeleton`, `Spinner`, `Toaster`. Utilisez-les plutôt que de refaire un bouton ou un champ dans un écran.
