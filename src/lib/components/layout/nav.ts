import type { LucideIcon } from '@lucide/svelte';
import BookOpen from '@lucide/svelte/icons/book-open';
import CalendarDays from '@lucide/svelte/icons/calendar-days';
import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import House from '@lucide/svelte/icons/house';
import Settings from '@lucide/svelte/icons/settings';

import { resolve } from '$app/paths';
import type { CustomSite, SiteId } from '#lib/api/types.js';
import {
	PRESET_SITES,
	SITE_ROUTE_PREFIX,
	siteIcon,
	siteRoute,
	type SiteRoute
} from '#lib/components/portal/sites.js';

/** Pages qui ont leur propre route. */
export type PageRoute =
	'/' | '/courses' | '/assignments' | '/calendar' | '/grades' | '/extranet' | '/settings';

/** Rubrique : une page, ou un site sans page à lui (`/site/<id>`). */
export type NavRoute = PageRoute | SiteRoute;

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
export const HOME_ROUTE: PageRoute = '/';

export function isSiteRoute(route: string): route is SiteRoute {
	return route.startsWith(SITE_ROUTE_PREFIX) && route.length > SITE_ROUTE_PREFIX.length;
}

/** Site d'une rubrique `/site/<id>` (Messagerie, Teams, sites ajoutés…), sinon `null`. */
export function routeSite(route: NavRoute): SiteId | null {
	return isSiteRoute(route) ? route.slice(SITE_ROUTE_PREFIX.length) : null;
}

/** Plus grand nombre de messages non lus écrit en entier sur une rubrique (au-delà : « 99+ »). */
export const UNREAD_BADGE_MAX = 99;

/** Texte de la pastille des messages non lus : « 3 », « 99+ » au-delà de 99 ; `null` à 0. */
export function unreadBadge(count: number): string | null {
	if (!Number.isFinite(count) || count < 1) return null;
	return count > UNREAD_BADGE_MAX ? `${UNREAD_BADGE_MAX}+` : String(Math.floor(count));
}

/** Nombre de messages non lus en toutes lettres : « 1 message non lu », « 3 messages non lus ». */
export function unreadLabel(count: number): string {
	return count > 1 ? `${count} messages non lus` : `${count} message non lu`;
}

/** Adresse d'une rubrique dans l'application (chemin de base compris). */
export function navHref(route: NavRoute): string {
	if (isSiteRoute(route)) {
		return resolve('/site/[id]', { id: route.slice(SITE_ROUTE_PREFIX.length) });
	}
	return resolve(route);
}

/**
 * Rubriques principales dans l'ordre par défaut, sites préréglés compris. Miroir de
 * `MAIN_NAV_ROUTES` dans `src-tauri/src/models.rs`, qui valide l'ordre et les rubriques
 * masquées enregistrés. Les sites ajoutés viennent ensuite (`customNav`).
 */
export const MAIN_NAV: readonly NavItem[] = [
	{ route: '/', label: 'Accueil', icon: House },
	{ route: '/courses', label: 'Cours', icon: BookOpen },
	{ route: '/assignments', label: 'Devoirs', icon: ClipboardList },
	{ route: '/calendar', label: 'Calendrier', icon: CalendarDays },
	...PRESET_SITES.map(({ route, label, icon }) => ({ route, label, icon }))
];

/** Rubriques des sites ajoutés, dans leur ordre d'ajout. */
export function customNav(sites: readonly CustomSite[]): NavItem[] {
	return sites.map((site) => ({
		route: siteRoute(site.id),
		label: site.name,
		icon: siteIcon(site.icon)
	}));
}

/** Paramètres : toujours visible, en bas de la barre latérale. */
export const SETTINGS_NAV: NavItem = {
	route: '/settings',
	label: 'Paramètres',
	icon: Settings,
	key: ','
};

/**
 * Pages qui affichent un site intégré : elles occupent toute la zone de contenu, sans
 * défilement ni largeur maximale.
 */
export function isPortalPath(pathname: string): boolean {
	if (pathname === resolve('/grades') || pathname === resolve('/extranet')) return true;
	const sitePrefix = navHref('/site/x').slice(0, -1);
	return pathname.startsWith(sitePrefix) && pathname.length > sitePrefix.length;
}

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

/** Ordre par défaut avec les sites ajoutés : celui que « Réinitialiser » rétablit. */
export function defaultOrder(sites: readonly CustomSite[]): NavRoute[] {
	return [...MAIN_NAV, ...customNav(sites)].map((item) => item.route);
}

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
 * par défaut puis les sites ajoutés, au moins une rubrique visible, page de démarrage visible
 * sinon l'accueil) : des réglages lus depuis le cache local ou écrits par une autre version
 * restent utilisables.
 */
export function sidebarNav(prefs: SidebarPrefs, sites: readonly CustomSite[] = []): SidebarNav {
	const items = [...MAIN_NAV, ...customNav(sites)];
	const ordered: NavItem[] = [];
	for (const route of [...prefs.sidebarOrder, ...items.map((item) => item.route)]) {
		const item = items.find((entry) => entry.route === route);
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
