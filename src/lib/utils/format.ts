/**
 * Formatage des dates, durées, tailles et notes pour l'interface (français).
 * Toutes les dates du contrat IPC sont des chaînes ISO 8601 en UTC : elles sont affichées
 * dans le fuseau horaire local.
 */
import {
	addDays,
	differenceInCalendarDays,
	endOfDay,
	endOfWeek,
	isSameDay,
	startOfDay,
	startOfWeek
} from 'date-fns';

import type { IsoDateTime } from '#lib/api/types.js';

const LOCALE = 'fr-FR';

/** Convertit une date ISO en `Date`, ou `null` si elle est absente ou invalide. */
export function parseDate(iso: IsoDateTime | null | undefined): Date | null {
	if (!iso) return null;
	const date = new Date(iso);
	return Number.isNaN(date.getTime()) ? null : date;
}

const timeFormat = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit' });
const dayFormat = new Intl.DateTimeFormat(LOCALE, {
	weekday: 'long',
	day: 'numeric',
	month: 'long'
});
const shortDayFormat = new Intl.DateTimeFormat(LOCALE, {
	weekday: 'short',
	day: 'numeric',
	month: 'short'
});
const dateFormat = new Intl.DateTimeFormat(LOCALE, {
	day: 'numeric',
	month: 'long',
	year: 'numeric'
});
const shortDateFormat = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'short' });
const monthFormat = new Intl.DateTimeFormat(LOCALE, { month: 'long', year: 'numeric' });
const relativeFormat = new Intl.RelativeTimeFormat(LOCALE, { numeric: 'auto' });

export function capitalize(text: string): string {
	return text.charAt(0).toUpperCase() + text.slice(1);
}

/** « 08:30 » */
export function formatTime(date: Date): string {
	return timeFormat.format(date);
}

/** « Lundi 2 septembre » */
export function formatDay(date: Date): string {
	return capitalize(dayFormat.format(date));
}

/** « lun. 2 sept. » */
export function formatShortDay(date: Date): string {
	return shortDayFormat.format(date);
}

/** « 2 septembre 2026 » */
export function formatDate(date: Date): string {
	return dateFormat.format(date);
}

/** « 2 sept. » */
export function formatShortDate(date: Date): string {
	return shortDateFormat.format(date);
}

/** « Septembre 2026 » */
export function formatMonth(date: Date): string {
	return capitalize(monthFormat.format(date));
}

/** « 08:30 – 10:00 », ou « Toute la journée ». */
export function formatTimeRange(start: Date, end: Date | null, allDay = false): string {
	if (allDay) return 'Toute la journée';
	if (!end) return formatTime(start);
	if (!isSameDay(start, end))
		return `${formatShortDay(start)} ${formatTime(start)} – ${formatShortDay(end)} ${formatTime(end)}`;
	return `${formatTime(start)} – ${formatTime(end)}`;
}

/**
 * Date d'échéance lisible : « aujourd'hui à 23:59 », « demain à 12:00 », « jeudi à 18:00 »
 * (dans la semaine), sinon « 12 oct. à 18:00 ».
 */
export function formatDue(date: Date, now = new Date()): string {
	const days = differenceInCalendarDays(date, now);
	const time = formatTime(date);
	if (days === 0) return `aujourd'hui à ${time}`;
	if (days === 1) return `demain à ${time}`;
	if (days === -1) return `hier à ${time}`;
	if (days > 1 && days < 7) {
		return `${new Intl.DateTimeFormat(LOCALE, { weekday: 'long' }).format(date)} à ${time}`;
	}
	return `${formatShortDate(date)} à ${time}`;
}

/** « il y a 3 heures », « dans 2 jours »… */
export function formatRelative(date: Date, now = new Date()): string {
	const seconds = Math.round((date.getTime() - now.getTime()) / 1000);
	const abs = Math.abs(seconds);
	if (abs < 60) return relativeFormat.format(seconds, 'second');
	if (abs < 3600) return relativeFormat.format(Math.round(seconds / 60), 'minute');
	if (abs < 86400) return relativeFormat.format(Math.round(seconds / 3600), 'hour');
	if (abs < 86400 * 30) return relativeFormat.format(Math.round(seconds / 86400), 'day');
	if (abs < 86400 * 365)
		return relativeFormat.format(Math.round(seconds / (86400 * 30)), 'month');
	return relativeFormat.format(Math.round(seconds / (86400 * 365)), 'year');
}

/** « 1h30 », « 45 min ». */
export function formatDuration(minutes: number): string {
	if (minutes < 60) return `${Math.round(minutes)} min`;
	const hours = Math.floor(minutes / 60);
	const rest = Math.round(minutes % 60);
	return rest === 0 ? `${hours} h` : `${hours} h ${String(rest).padStart(2, '0')}`;
}

const sizeUnits = ['octets', 'Ko', 'Mo', 'Go'] as const;
const numberFormat = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 1 });
const gradeFormat = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 2 });

/** « 2,4 Mo » */
export function formatSize(bytes: number): string {
	let value = bytes;
	let unit = 0;
	while (value >= 1024 && unit < sizeUnits.length - 1) {
		value /= 1024;
		unit += 1;
	}
	return `${unit === 0 ? Math.round(value) : numberFormat.format(value)} ${sizeUnits[unit]}`;
}

/** Nombre avec au plus deux décimales, à la française (« 14,25 »). */
export function formatNumber(value: number): string {
	return gradeFormat.format(value);
}

/** Pluriel simple : `plural(3, 'devoir')` → « 3 devoirs ». */
export function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
	return `${count} ${count > 1 ? pluralForm : singular}`;
}

// ---------------------------------------------------------------------------
// Bornes de périodes
// ---------------------------------------------------------------------------

/** Semaine du lundi au dimanche. */
export const WEEK_OPTIONS = { weekStartsOn: 1 } as const;

export function weekStart(date: Date): Date {
	return startOfWeek(date, WEEK_OPTIONS);
}

export function weekEnd(date: Date): Date {
	return endOfWeek(date, WEEK_OPTIONS);
}

/** Début et fin (exclue) de la journée de `date`. */
export function dayRange(date: Date): { from: Date; to: Date } {
	const from = startOfDay(date);
	return { from, to: addDays(from, 1) };
}

export { addDays, endOfDay, isSameDay, startOfDay };
