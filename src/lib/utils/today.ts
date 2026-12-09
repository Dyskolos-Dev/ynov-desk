/**
 * Logique pure de la page d'accueil « Aujourd'hui » : prochain cours, compte à rebours,
 * devoirs de la semaine, dernières notes. Aucune dépendance à l'interface ni à l'horloge
 * (l'heure courante est toujours passée en paramètre).
 */
import { differenceInCalendarDays } from 'date-fns';

import type { Assignment, Grade } from '#lib/api/types.js';

import { isSubmitted } from './assignments.js';
import { overlapsDay, type DisplayEvent } from './calendar.js';
import { parseDate, startOfDay } from './format.js';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** Fenêtre « cette semaine » : sept jours autour de maintenant. */
export const WEEK_WINDOW_DAYS = 7;

/** Nombre de notes affichées par « Dernières notes ». */
export const LATEST_GRADES_COUNT = 5;

// ---------------------------------------------------------------------------
// Salutation
// ---------------------------------------------------------------------------

/** Moment de la journée, pour la salutation et son icône. */
export type DayPeriod = 'morning' | 'noon' | 'afternoon' | 'evening' | 'night';

export interface Greeting {
	period: DayPeriod;
	/** « Bonjour » ou « Bonsoir ». */
	hello: string;
	/** Phrase d'accompagnement : « Bonne matinée ! », « Bonne soirée ! »… */
	line: string;
}

/** Tranches horaires : 5 h, 12 h, 14 h, 18 h, 22 h. */
export function dayPeriod(now: Date): DayPeriod {
	const hour = now.getHours();
	if (hour >= 5 && hour < 12) return 'morning';
	if (hour >= 12 && hour < 14) return 'noon';
	if (hour >= 14 && hour < 18) return 'afternoon';
	if (hour >= 18 && hour < 22) return 'evening';
	return 'night';
}

/** Samedi ou dimanche. */
export function isWeekend(date: Date): boolean {
	const day = date.getDay();
	return day === 0 || day === 6;
}

/** Salutation selon l'heure (et le week-end, le jour). */
export function greeting(now: Date): Greeting {
	const period = dayPeriod(now);
	const weekend = isWeekend(now);
	switch (period) {
		case 'morning':
			return {
				period,
				hello: 'Bonjour',
				line: weekend ? 'Bon week-end !' : 'Bonne matinée !'
			};
		case 'noon':
			return { period, hello: 'Bonjour', line: 'Bon appétit !' };
		case 'afternoon':
			return {
				period,
				hello: 'Bonjour',
				line: weekend ? 'Bon week-end !' : 'Bon après-midi !'
			};
		case 'evening':
			return { period, hello: 'Bonsoir', line: 'Bonne soirée !' };
		case 'night':
			return { period, hello: 'Bonsoir', line: 'Il se fait tard, pense à te reposer.' };
	}
}

// ---------------------------------------------------------------------------
// Prochain cours
// ---------------------------------------------------------------------------

export interface NextCourse {
	item: DisplayEvent;
	/** `current` : le cours est commencé ; `upcoming` : il commence plus tard. */
	phase: 'current' | 'upcoming';
	/** Jour du début du cours. */
	day: 'today' | 'tomorrow';
}

/**
 * Un cours est un événement horaire d'un calendrier iCal (emploi du temps) : les journées
 * entières et les échéances Moodle n'en sont pas.
 */
export function isCourse(item: DisplayEvent): boolean {
	return !item.event.allDay && item.event.source === 'ical';
}

/**
 * Cours à mettre en avant : celui en cours, sinon le prochain d'aujourd'hui, sinon le premier
 * de demain, sinon `null`. `items` peut être dans n'importe quel ordre.
 */
export function nextCourse(items: DisplayEvent[], now: Date): NextCourse | null {
	const t = now.getTime();
	const courses = items.filter(isCourse).sort((a, b) => a.start.getTime() - b.start.getTime());

	const current = courses.find((item) => item.start.getTime() <= t && item.end.getTime() > t);
	if (current) return { item: current, phase: 'current', day: 'today' };

	const upcoming = courses.find((item) => item.start.getTime() > t);
	if (!upcoming) return null;
	const days = differenceInCalendarDays(upcoming.start, now);
	if (days === 0) return { item: upcoming, phase: 'upcoming', day: 'today' };
	if (days === 1) return { item: upcoming, phase: 'upcoming', day: 'tomorrow' };
	return null;
}

/** « 11 h 30 », « 9 h » : l'heure à la française, sans zéro initial. */
export function formatClock(date: Date): string {
	const minutes = date.getMinutes();
	return minutes === 0
		? `${date.getHours()} h`
		: `${date.getHours()} h ${String(minutes).padStart(2, '0')}`;
}

/** « 25 min », « 1 h 05 », « 2 h » pour une durée en minutes entières (≥ 1). */
export function formatLead(minutes: number): string {
	if (minutes < 60) return `${minutes} min`;
	const hours = Math.floor(minutes / 60);
	const rest = minutes % 60;
	return rest === 0 ? `${hours} h` : `${hours} h ${String(rest).padStart(2, '0')}`;
}

/** Compte à rebours découpé pour l'affichage : petite amorce, grande valeur, précision. */
export interface Countdown {
	/** « Se termine dans », « Commence dans », « Demain à ». */
	lead: string;
	/** « 25 min », « 1 h 05 », « 8 h 30 ». */
	value: string;
	/** « fin à 11 h 30 », « à 14 h » ; absent pour demain. */
	detail: string | null;
}

/**
 * Minutes entières de `now` à `target`, arrondies à la minute supérieure : « dans 1 min »
 * jusqu'à l'heure exacte.
 */
function minutesUntil(target: Date, now: Date): number {
	return Math.max(1, Math.ceil((target.getTime() - now.getTime()) / MINUTE));
}

/**
 * Compte à rebours : « Se termine dans 42 min », « Commence dans 1 h 05 », « Demain à 8 h 30 ».
 */
export function countdownParts(next: NextCourse, now: Date): Countdown {
	const { start, end } = next.item;
	if (next.phase === 'current') {
		return {
			lead: 'Se termine dans',
			value: formatLead(minutesUntil(end, now)),
			detail: `fin à ${formatClock(end)}`
		};
	}
	if (next.day === 'tomorrow') {
		return { lead: 'Demain à', value: formatClock(start), detail: null };
	}
	return {
		lead: 'Commence dans',
		value: formatLead(minutesUntil(start, now)),
		detail: `à ${formatClock(start)}`
	};
}

/** Avancement d'un événement en pour cent (0 avant le début, 100 après la fin). */
export function progressPercent(item: DisplayEvent, now: Date): number {
	const total = item.end.getTime() - item.start.getTime();
	if (total <= 0) return 100;
	const elapsed = now.getTime() - item.start.getTime();
	return Math.max(0, Math.min(100, (elapsed / total) * 100));
}

/** Cours suivant celui mis en avant, le même jour : « Ensuite : … ». */
export function courseAfter(items: DisplayEvent[], next: NextCourse): DisplayEvent | null {
	const ref = next.item;
	return (
		items
			.filter(
				(item) =>
					isCourse(item) &&
					item.key !== ref.key &&
					item.start.getTime() >= ref.end.getTime() &&
					differenceInCalendarDays(item.start, ref.start) === 0
			)
			.sort((a, b) => a.start.getTime() - b.start.getTime())[0] ?? null
	);
}

/** Cours (au sens de `isCourse`) qui touchent la journée de `now`. */
export function coursesOfDay(items: DisplayEvent[], now: Date): DisplayEvent[] {
	const day = startOfDay(now);
	return items.filter((item) => isCourse(item) && overlapsDay(item, day));
}

// ---------------------------------------------------------------------------
// À rendre cette semaine
// ---------------------------------------------------------------------------

export interface DueItem {
	assignment: Assignment;
	due: Date;
	/** Non rendu et échéance dépassée. */
	overdue: boolean;
}

/**
 * Devoirs non rendus dont l'échéance tombe dans la semaine : de `days` jours avant maintenant
 * (les retards récents, signalés) à `days` jours après. Triés par échéance croissante : les
 * retards d'abord.
 */
export function dueThisWeek(
	assignments: Assignment[],
	now: Date,
	days = WEEK_WINDOW_DAYS
): DueItem[] {
	const t = now.getTime();
	const items: DueItem[] = [];
	for (const assignment of assignments) {
		if (isSubmitted(assignment)) continue;
		const due = parseDate(assignment.dueDate);
		if (!due) continue;
		const delta = due.getTime() - t;
		if (Math.abs(delta) > days * DAY) continue;
		items.push({ assignment, due, overdue: delta < 0 });
	}
	return items.sort((a, b) => a.due.getTime() - b.due.getTime());
}

/** Urgence d'un devoir : en retard, pour aujourd'hui, ou plus tard dans la semaine. */
export type DueUrgency = 'overdue' | 'today' | 'week';

export function dueUrgency(item: DueItem, now: Date): DueUrgency {
	if (item.overdue) return 'overdue';
	return differenceInCalendarDays(item.due, now) <= 0 ? 'today' : 'week';
}

/** Étiquette courte de l'urgence : « En retard », « Aujourd'hui », « Demain », « Dans 3 jours ». */
export function dueLabel(item: DueItem, now: Date): string {
	const urgency = dueUrgency(item, now);
	if (urgency === 'overdue') return 'En retard';
	if (urgency === 'today') return "Aujourd'hui";
	const days = differenceInCalendarDays(item.due, now);
	return days === 1 ? 'Demain' : `Dans ${days} jours`;
}

// ---------------------------------------------------------------------------
// Dernières notes
// ---------------------------------------------------------------------------

/** Les notes les plus récemment attribuées (les notes sans date passent en dernier). */
export function latestGrades(grades: Grade[], limit = LATEST_GRADES_COUNT): Grade[] {
	const time = (grade: Grade) => parseDate(grade.gradedAt)?.getTime() ?? Number.NEGATIVE_INFINITY;
	return grades
		.map((grade, index) => ({ grade, index, at: time(grade) }))
		.sort((a, b) => (a.at === b.at ? a.index - b.index : b.at - a.at))
		.slice(0, limit)
		.map((entry) => entry.grade);
}
