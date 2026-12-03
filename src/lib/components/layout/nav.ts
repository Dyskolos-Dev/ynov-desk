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
	/** Raccourci Ctrl+<touche>. */
	key: string;
}

export const MAIN_NAV: NavItem[] = [
	{ route: '/', label: 'Accueil', icon: House, key: '1' },
	{ route: '/courses', label: 'Cours', icon: BookOpen, key: '2' },
	{ route: '/assignments', label: 'Devoirs', icon: ClipboardList, key: '3' },
	{ route: '/calendar', label: 'Calendrier', icon: CalendarDays, key: '4' },
	{ route: '/grades', label: 'Notes (Hyperplanning)', icon: GraduationCap, key: '5' },
	{ route: '/extranet', label: 'Extranet', icon: Globe, key: '6' }
];

export const SETTINGS_NAV: NavItem = {
	route: '/settings',
	label: 'Paramètres',
	icon: Settings,
	key: ','
};

export const ALL_NAV: NavItem[] = [...MAIN_NAV, SETTINGS_NAV];

/**
 * Pages qui affichent un site intégré (extranet, Hyperplanning) : elles occupent toute la zone
 * de contenu, sans défilement ni largeur maximale.
 */
export const PORTAL_ROUTES: NavRoute[] = ['/grades', '/extranet'];
