/**
 * Logique pure de la page d'accueil « Aujourd'hui » : prochain cours, compte à rebours,
 * devoirs de la semaine, dernières notes. Aucune dépendance à l'interface ni à l'horloge
 * (l'heure courante est toujours passée en paramètre).
 */
import { differenceInCalendarDays } from 'date-fns';

import type { Assignment, Grade } from '#lib/api/types.js';

import { isSubmitted } from './assignments.js';
import type { DisplayEvent } from './calendar.js';
import { parseDate } from './format.js';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** Fenêtre « cette semaine » : sept jours autour de maintenant. */
export const WEEK_WINDOW_DAYS = 7;

/** Nombre de notes affichées par « Dernières notes ». */
export const LATEST_GRADES_COUNT = 5;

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
function formatLead(minutes: number): string {
	if (minutes < 60) return `${minutes} min`;
	const hours = Math.floor(minutes / 60);
	const rest = minutes % 60;
	return rest === 0 ? `${hours} h` : `${hours} h ${String(rest).padStart(2, '0')}`;
}

/**
 * Compte à rebours : « en cours, fin à 11 h 30 », « dans 25 min », « dans 1 h 05 »,
 * « demain à 8 h 30 ».
 */
export function countdownText(next: NextCourse, now: Date): string {
	if (next.phase === 'current') return `en cours, fin à ${formatClock(next.item.end)}`;
	if (next.day === 'tomorrow') return `demain à ${formatClock(next.item.start)}`;
	// Arrondi à la minute supérieure : « dans 1 min » jusqu'à l'heure exacte.
	const minutes = Math.max(1, Math.ceil((next.item.start.getTime() - now.getTime()) / MINUTE));
	return `dans ${formatLead(minutes)}`;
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
