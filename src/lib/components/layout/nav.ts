import type { LucideIcon } from '@lucide/svelte';
import BookOpen from '@lucide/svelte/icons/book-open';
import CalendarDays from '@lucide/svelte/icons/calendar-days';
import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import Globe from '@lucide/svelte/icons/globe';
import GraduationCap from '@lucide/svelte/icons/graduation-cap';
import House from '@lucide/svelte/icons/house';
import Settings from '@lucide/svelte/icons/settings';

export type NavRoute =
	'/' | '/courses' | '/assignments' | '/calendar' | '/grades' | '/extranet' | '/settings';

export interface NavItem {
	route: NavRoute;
	label: string;
	icon: LucideIcon;
	/**
	 * Raccourci Ctrl+<touche>. Celui des rubriques principales suit leur rang parmi les
	 * rubriques visibles (voir `sidebarNav`) ; absent pour une rubrique masquée.
	 */
	key?: string;
}

/** Page d'accueil : page de démarrage par défaut et de repli. */
export const HOME_ROUTE: NavRoute = '/';

/**
 * Rubriques principales dans l'ordre par défaut. Miroir de `MAIN_NAV_ROUTES` dans
 * `src-tauri/src/models.rs`, qui valide l'ordre et les rubriques masquées enregistrés.
 */
export const MAIN_NAV: readonly NavItem[] = [
	{ route: '/', label: 'Accueil', icon: House },
	{ route: '/courses', label: 'Cours', icon: BookOpen },
	{ route: '/assignments', label: 'Devoirs', icon: ClipboardList },
	{ route: '/calendar', label: 'Calendrier', icon: CalendarDays },
	{ route: '/grades', label: 'Notes (Hyperplanning)', icon: GraduationCap },
	{ route: '/extranet', label: 'Extranet', icon: Globe }
];

/** Paramètres : toujours visible, en bas de la barre latérale. */
export const SETTINGS_NAV: NavItem = {
	route: '/settings',
	label: 'Paramètres',
	icon: Settings,
	key: ','
};

/** Toutes les pages, dans l'ordre par défaut (recherche rapide). */
export const ALL_NAV: readonly NavItem[] = [...MAIN_NAV, SETTINGS_NAV];

/**
 * Pages qui affichent un site intégré (extranet, Hyperplanning) : elles occupent toute la zone
 * de contenu, sans défilement ni largeur maximale.
 */
export const PORTAL_ROUTES: NavRoute[] = ['/grades', '/extranet'];

/** Disposition de la barre latérale choisie dans Paramètres. */
export interface SidebarPrefs {
	sidebarOrder: readonly string[];
	hiddenNavItems: readonly string[];
	startPage: string;
}

export const DEFAULT_SIDEBAR: SidebarPrefs = {
	sidebarOrder: MAIN_NAV.map((item) => item.route),
	hiddenNavItems: [],
	startPage: HOME_ROUTE
};

/** Rubrique principale avec son état dans la barre latérale. */
export interface SidebarEntry extends NavItem {
	hidden: boolean;
}

export interface SidebarNav {
	/** Toutes les rubriques principales, dans l'ordre choisi. */
	entries: SidebarEntry[];
	/** Rubriques affichées, avec leur raccourci Ctrl+1…N. */
	visible: NavItem[];
	/** Page ouverte au lancement. */
	startPage: NavRoute;
}

/**
 * Applique les réglages de la barre latérale avec les mêmes règles que `settings::normalize`
 * côté Rust (routes inconnues ou en double ignorées, rubriques manquantes ajoutées dans l'ordre
 * par défaut, au moins une rubrique visible, page de démarrage visible sinon l'accueil) : des
 * réglages lus depuis le cache local ou écrits par une autre version restent utilisables.
 */
export function sidebarNav(prefs: SidebarPrefs): SidebarNav {
	const ordered: NavItem[] = [];
	for (const route of [...prefs.sidebarOrder, ...DEFAULT_SIDEBAR.sidebarOrder]) {
		const item = MAIN_NAV.find((entry) => entry.route === route);
		if (item && !ordered.includes(item)) ordered.push(item);
	}

	let entries = ordered.map((item) => ({
		...item,
		hidden: prefs.hiddenNavItems.includes(item.route)
	}));
	if (entries.every((entry) => entry.hidden)) {
		entries = entries.map((entry) => ({ ...entry, hidden: false }));
	}

	const visible = entries
		.filter((entry) => !entry.hidden)
		.map(({ route, label, icon }, index) => ({
			route,
			label,
			icon,
			key: index < 9 ? String(index + 1) : undefined
		}));

	const startPage =
		prefs.startPage === SETTINGS_NAV.route
			? SETTINGS_NAV.route
			: (visible.find((item) => item.route === prefs.startPage)?.route ?? HOME_ROUTE);

	return { entries, visible, startPage };
}
