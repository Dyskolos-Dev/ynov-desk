import type { Accent, Density, Settings, TextSize } from '#lib/api/types.js';

/**
 * Personnalisation de l'interface : couleur d'accent, taille du texte, densité.
 *
 * Chaque réglage devient un attribut de <html> (`data-accent`, `data-text-size`,
 * `data-density`) auquel répondent les variables de `src/app.css`. Les réglages d'apparence et
 * de barre latérale sont aussi copiés dans `localStorage` : le script de `src/app.html` les
 * applique avant le premier rendu (pas de flash du style par défaut), et la barre latérale et
 * la page de démarrage (`src/routes/+layout.ts`) s'en servent avant le chargement des réglages.
 */

/** Clé localStorage lue par le script de `src/app.html` avant le premier rendu. */
export const APPEARANCE_STORAGE_KEY = 'ynov-desk:appearance';

/**
 * Palette d'accents de l'apparence mémorisée : `src/app.html` n'applique avant le premier rendu
 * qu'un accent mémorisé avec la palette actuelle (sept couleurs de la DA v2, depuis la 2.0) ;
 * un accent de la 1.x attend les réglages, que le backend a convertis.
 */
export const ACCENT_PALETTE = 2;

export type AppearancePrefs = Pick<
	Settings,
	'accent' | 'textSize' | 'density' | 'sidebarOrder' | 'hiddenNavItems' | 'startPage'
>;

/** Couleurs d'accent proposées : la palette de la DA v2, dans l'ordre du dégradé du logo. */
export const ACCENTS: readonly { value: Accent; label: string }[] = [
	{ value: 'green', label: 'Vert' },
	{ value: 'turquoise', label: 'Turquoise' },
	{ value: 'blue', label: 'Bleu' },
	{ value: 'indigo', label: 'Indigo' },
	{ value: 'violet', label: 'Violet' },
	{ value: 'rose', label: 'Rose' },
	{ value: 'orange', label: 'Orange' }
];

export const TEXT_SIZES: readonly { value: TextSize; label: string }[] = [
	{ value: 'small', label: 'Petit' },
	{ value: 'normal', label: 'Normal' },
	{ value: 'large', label: 'Grand' }
];

export const DENSITIES: readonly { value: Density; label: string }[] = [
	{ value: 'comfortable', label: 'Confortable' },
	{ value: 'compact', label: 'Compact' }
];

/** Applique l'apparence à l'interface et la mémorise pour le prochain démarrage. */
export function applyAppearance(prefs: AppearancePrefs): void {
	const root = document.documentElement;
	root.dataset.accent = prefs.accent;
	root.dataset.textSize = prefs.textSize;
	root.dataset.density = prefs.density;

	const cached: AppearancePrefs & { accentPalette: number } = {
		accent: prefs.accent,
		accentPalette: ACCENT_PALETTE,
		textSize: prefs.textSize,
		density: prefs.density,
		sidebarOrder: prefs.sidebarOrder,
		hiddenNavItems: prefs.hiddenNavItems,
		startPage: prefs.startPage
	};
	try {
		localStorage.setItem(APPEARANCE_STORAGE_KEY, JSON.stringify(cached));
	} catch {
		// Stockage indisponible : l'apparence sera réappliquée au chargement des réglages.
	}
}

const isStringArray = (value: unknown): value is string[] =>
	Array.isArray(value) && value.every((item) => typeof item === 'string');

/**
 * Barre latérale et page de démarrage mémorisées au dernier lancement, ou `null`. Les valeurs
 * sont seulement vérifiées en forme : `sidebarNav` (nav.ts) écarte les routes inconnues.
 */
export function cachedSidebarPrefs(): Pick<
	AppearancePrefs,
	'sidebarOrder' | 'hiddenNavItems' | 'startPage'
> | null {
	try {
		const raw = localStorage.getItem(APPEARANCE_STORAGE_KEY);
		if (!raw) return null;
		const parsed: unknown = JSON.parse(raw);
		if (typeof parsed !== 'object' || parsed === null) return null;
		const { sidebarOrder, hiddenNavItems, startPage } = parsed as Record<string, unknown>;
		if (!isStringArray(sidebarOrder) || !isStringArray(hiddenNavItems)) return null;
		if (typeof startPage !== 'string') return null;
		return { sidebarOrder, hiddenNavItems, startPage };
	} catch {
		return null;
	}
}
