/**
 * Couleurs de la DA v2 pour le contenu : une matière, un cours ou un événement prend toujours
 * la même couleur de la palette, sur toutes les pages (Cours, Notes, Devoirs, Calendrier).
 *
 * Les rubriques ont leur couleur fixe (branding/da-v2/TOKENS.md) ; les matières et les cours se
 * répartissent sur les sept couleurs du logo, d'après leur nom.
 */
import type { ChipColor } from '#lib/components/ui/index.js';

/** Les sept couleurs du logo, dans l'ordre du dégradé. */
export type PaletteColor = 'green' | 'turquoise' | 'blue' | 'indigo' | 'violet' | 'rose' | 'orange';

/** Ordre de répartition des matières : couleurs voisines éloignées l'une de l'autre. */
const SUBJECT_ORDER: readonly PaletteColor[] = [
	'blue',
	'orange',
	'green',
	'violet',
	'turquoise',
	'rose',
	'indigo'
];

/**
 * Valeurs hexadécimales de la palette (miroir de `--color-brand-*` dans `src/app.css`) : pour les
 * couleurs enregistrées (abonnements iCal) et les styles calculés (événements du calendrier).
 */
export const PALETTE_HEX: Record<PaletteColor | 'gray', string> = {
	green: '#34c759',
	turquoise: '#00c2c7',
	blue: '#0a84ff',
	indigo: '#6c5cf5',
	violet: '#c44fe0',
	rose: '#ff375f',
	orange: '#ff9500',
	gray: '#6e6e73'
};

/** Couleur de rubrique du Calendrier pour les échéances Moodle : celle des Cours. */
export const MOODLE_EVENT_COLOR = PALETTE_HEX.green;

/** Couleurs proposées pour un abonnement iCal (Hyperplanning, en bleu, d'abord). */
export const SUBSCRIPTION_COLORS: readonly string[] = [
	PALETTE_HEX.blue,
	PALETTE_HEX.green,
	PALETTE_HEX.turquoise,
	PALETTE_HEX.indigo,
	PALETTE_HEX.violet,
	PALETTE_HEX.rose,
	PALETTE_HEX.orange,
	PALETTE_HEX.gray
];

/** Nom lisible d'une couleur proposée (lecteurs d'écran). */
export const COLOR_NAMES: Record<string, string> = {
	[PALETTE_HEX.green]: 'Vert',
	[PALETTE_HEX.turquoise]: 'Turquoise',
	[PALETTE_HEX.blue]: 'Bleu',
	[PALETTE_HEX.indigo]: 'Indigo',
	[PALETTE_HEX.violet]: 'Violet',
	[PALETTE_HEX.rose]: 'Rose',
	[PALETTE_HEX.orange]: 'Orange',
	[PALETTE_HEX.gray]: 'Gris'
};

/**
 * Couleurs des versions 1.x (préréglages des abonnements, échéances Moodle, couleurs choisies
 * par le backend) et leur équivalent dans la DA : les calendriers déjà ajoutés passent à la
 * nouvelle palette sans rien changer à leurs réglages. Une couleur personnalisée reste telle
 * quelle.
 */
const LEGACY_COLORS: Record<string, string> = {
	// Échéances Moodle (backend, puis valeur par défaut de l'interface).
	'#f97316': MOODLE_EVENT_COLOR,
	'#e07a2e': MOODLE_EVENT_COLOR,
	// Premier préréglage : l'emploi du temps Hyperplanning ajouté à l'accueil.
	'#14a37f': PALETTE_HEX.blue,
	'#0ea5e9': PALETTE_HEX.turquoise,
	'#14b8a6': PALETTE_HEX.turquoise,
	'#10b981': PALETTE_HEX.green,
	'#84cc16': PALETTE_HEX.green,
	'#6366f1': PALETTE_HEX.indigo,
	'#8b5cf6': PALETTE_HEX.violet,
	'#a855f7': PALETTE_HEX.violet,
	'#ec4899': PALETTE_HEX.rose,
	'#ef4444': PALETTE_HEX.rose,
	'#f59e0b': PALETTE_HEX.orange,
	'#64748b': PALETTE_HEX.gray
};

/** Couleur d'un événement ou d'un abonnement, ramenée à la palette de la DA. */
export function paletteEventColor(color: string): string {
	return LEGACY_COLORS[color.trim().toLowerCase()] ?? color;
}

/** Clé de comparaison : casse, accents et espaces ignorés (« Réseaux » = « reseaux »). */
function normalizeKey(key: string): string {
	return key.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase().replace(/\s+/g, ' ').trim();
}

/**
 * Couleur de la DA d'une matière ou d'un cours, stable d'une page à l'autre : dérivée de son
 * nom (nom complet du cours Moodle, nom de la matière Hyperplanning). Sans nom : bleu.
 */
export function subjectColor(name: string | null | undefined): PaletteColor {
	const key = normalizeKey(name ?? '');
	if (!key) return 'blue';
	// FNV-1a 32 bits : rapide, bien réparti sur des noms courts.
	let hash = 0x811c9dc5;
	for (let index = 0; index < key.length; index += 1) {
		hash ^= key.charCodeAt(index);
		hash = Math.imul(hash, 0x01000193);
	}
	return SUBJECT_ORDER[(hash >>> 0) % SUBJECT_ORDER.length] ?? 'blue';
}

/**
 * Classes d'une couleur de la DA, écrites en entier (Tailwind ne génère que celles qu'il trouve
 * dans le code) : `bar` barre verticale de 6 px des cartes de cours, `dot` pastille, `soft`
 * fond teinté avec l'icône de la couleur.
 */
export const COLOR_CLASSES: Record<
	Exclude<ChipColor, 'accent'>,
	{ bar: string; dot: string; soft: string }
> = {
	green: {
		bar: 'bg-brand-green',
		dot: 'bg-brand-green',
		soft: 'bg-brand-green/12 text-brand-green'
	},
	turquoise: {
		bar: 'bg-brand-turquoise',
		dot: 'bg-brand-turquoise',
		soft: 'bg-brand-turquoise/12 text-brand-turquoise'
	},
	blue: { bar: 'bg-brand-blue', dot: 'bg-brand-blue', soft: 'bg-brand-blue/12 text-brand-blue' },
	indigo: {
		bar: 'bg-brand-indigo',
		dot: 'bg-brand-indigo',
		soft: 'bg-brand-indigo/12 text-brand-indigo'
	},
	violet: {
		bar: 'bg-brand-violet',
		dot: 'bg-brand-violet',
		soft: 'bg-brand-violet/12 text-brand-violet'
	},
	rose: { bar: 'bg-brand-rose', dot: 'bg-brand-rose', soft: 'bg-brand-rose/12 text-brand-rose' },
	orange: {
		bar: 'bg-brand-orange',
		dot: 'bg-brand-orange',
		soft: 'bg-brand-orange/12 text-brand-orange'
	},
	gray: { bar: 'bg-border-strong', dot: 'bg-muted', soft: 'bg-surface-hover text-muted' }
};
