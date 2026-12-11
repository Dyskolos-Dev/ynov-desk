import { addDays, addMonths, startOfDay, startOfMonth } from 'date-fns';

import type { CalendarEvent, EventSource, IcalSubscription } from '#lib/api/types.js';
import {
	MOODLE_EVENT_COLOR,
	PALETTE_HEX,
	SUBSCRIPTION_COLORS
} from '#lib/components/courses/colors.js';

import { parseDate, weekStart } from './format.js';

export type CalendarView = 'week' | 'month' | 'agenda';

export const SOURCE_LABELS: Record<EventSource, string> = {
	moodle: 'Moodle',
	ical: 'iCal'
};

/** Couleurs par défaut des sources (lisibles en clair comme en sombre). */
export const SOURCE_COLORS: Record<EventSource, string> = {
	moodle: MOODLE_EVENT_COLOR,
	ical: PALETTE_HEX.blue
};

/** Couleurs proposées pour un abonnement iCal (palette de la DA). */
export const PRESET_COLORS = SUBSCRIPTION_COLORS;

/** Événement avec ses dates converties, prêt à afficher. */
export interface DisplayEvent {
	/** Clé unique (source, abonnement, identifiant, début). */
	key: string;
	event: CalendarEvent;
	start: Date;
	end: Date;
	color: string;
	/** Clé de filtre : `moodle` ou `ical:<id>`. */
	filterKey: string;
}

export function filterKey(event: CalendarEvent): string {
	return event.source === 'ical' ? `ical:${event.subscriptionId ?? ''}` : event.source;
}

export function toDisplayEvents(
	events: CalendarEvent[],
	subscriptions: IcalSubscription[]
): DisplayEvent[] {
	const colors = new Map(subscriptions.map((sub) => [sub.id, sub.color]));
	const result: DisplayEvent[] = [];
	const seen = new Set<string>();
	for (const event of events) {
		const start = parseDate(event.start);
		const key = `${event.source}:${event.subscriptionId ?? ''}:${event.id}:${event.start}`;
		// Une clé unique par événement (les vues s'en servent pour leurs listes).
		if (!start || seen.has(key)) continue;
		seen.add(key);
		let end = parseDate(event.end);
		if (!end || end.getTime() <= start.getTime()) {
			// Sans fin : journée entière (événement « toute la journée ») ou 30 minutes.
			end = event.allDay
				? addDays(startOfDay(start), 1)
				: new Date(start.getTime() + 30 * 60_000);
		}
		const color =
			event.color ??
			(event.subscriptionId ? colors.get(event.subscriptionId) : undefined) ??
			SOURCE_COLORS[event.source];
		result.push({ key, event, start, end, color, filterKey: filterKey(event) });
	}
	return result.sort((a, b) => a.start.getTime() - b.start.getTime());
}

/** Période affichée par une vue autour de la date `cursor` (fin exclue). */
export function viewRange(view: CalendarView, cursor: Date): { from: Date; to: Date } {
	if (view === 'week') {
		const from = weekStart(cursor);
		return { from, to: addDays(from, 7) };
	}
	if (view === 'month') {
		// Grille de 6 semaines commençant le lundi de la semaine du 1er.
		const from = weekStart(startOfMonth(cursor));
		return { from, to: addDays(from, 42) };
	}
	const from = startOfDay(cursor);
	return { from, to: addDays(from, 30) };
}

/** Date suivante / précédente pour la navigation. */
export function shiftCursor(view: CalendarView, cursor: Date, direction: 1 | -1): Date {
	if (view === 'week') return addDays(cursor, 7 * direction);
	if (view === 'month') return addMonths(startOfMonth(cursor), direction);
	return addDays(cursor, 30 * direction);
}

/** `true` si l'événement touche la journée commençant à `day`. */
export function overlapsDay(item: DisplayEvent, day: Date): boolean {
	const dayEnd = addDays(day, 1);
	return item.start.getTime() < dayEnd.getTime() && item.end.getTime() > day.getTime();
}

/** Événement placé dans une colonne de jour de la vue semaine. */
export interface PositionedEvent {
	item: DisplayEvent;
	/** Minutes depuis minuit, bornées à la journée. */
	startMinutes: number;
	endMinutes: number;
	/** Couloir (0…lanes-1) et nombre de couloirs du groupe de chevauchement. */
	lane: number;
	lanes: number;
}

/**
 * Place les événements minutés d'une journée en couloirs : les événements qui se
 * chevauchent se partagent la largeur de la colonne.
 */
export function layoutDay(items: DisplayEvent[], day: Date): PositionedEvent[] {
	const dayStart = day.getTime();
	const positioned = items
		.map((item) => ({
			item,
			startMinutes: Math.max(0, (item.start.getTime() - dayStart) / 60_000),
			endMinutes: Math.min(24 * 60, (item.end.getTime() - dayStart) / 60_000),
			lane: 0,
			lanes: 1
		}))
		.sort((a, b) => a.startMinutes - b.startMinutes || b.endMinutes - a.endMinutes);

	let cluster: typeof positioned = [];
	let clusterEnd = -1;
	const laneEnds: number[] = [];

	const closeCluster = () => {
		const lanes = Math.max(1, ...cluster.map((entry) => entry.lane + 1));
		for (const entry of cluster) entry.lanes = lanes;
		cluster = [];
		laneEnds.length = 0;
	};

	for (const entry of positioned) {
		// Durée d'affichage minimale de 20 minutes pour rester cliquable.
		const visualEnd = Math.max(entry.endMinutes, entry.startMinutes + 20);
		if (entry.startMinutes >= clusterEnd) closeCluster();
		let lane = laneEnds.findIndex((end) => end <= entry.startMinutes);
		if (lane === -1) {
			lane = laneEnds.length;
			laneEnds.push(visualEnd);
		} else {
			laneEnds[lane] = visualEnd;
		}
		entry.lane = lane;
		cluster.push(entry);
		clusterEnd = Math.max(clusterEnd, visualEnd);
	}
	closeCluster();
	return positioned;
}

/**
 * Fond teinté d'un événement : sa couleur mélangée à la surface (clair comme sombre). Mélange
 * en OKLab, sans interpolation de teinte : en OKLCH, le blanc (teinte 0) tirait un indigo vers
 * le rose.
 */
export function eventBackground(color: string, strength = 18): string {
	return `color-mix(in oklab, ${color} ${strength}%, var(--surface))`;
}
