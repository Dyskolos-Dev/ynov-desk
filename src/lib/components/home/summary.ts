import type { LucideIcon } from '@lucide/svelte';

/** Pastille de résumé sous la salutation : « 3 cours aujourd'hui », « 1 devoir en retard »… */
export interface SummaryItem {
	key: string;
	icon: LucideIcon;
	label: string;
	/** Page ouverte au clic. */
	route?: '/calendar' | '/assignments';
	tone?: 'neutral' | 'danger';
}
