import { differenceInCalendarDays } from 'date-fns';

import type { Assignment, SubmissionStatus } from '#lib/api/types.js';

import { parseDate, weekEnd } from './format.js';

export type DueGroup = 'overdue' | 'today' | 'week' | 'later' | 'noDate' | 'done';

export const DUE_GROUP_LABELS: Record<DueGroup, string> = {
	overdue: 'En retard',
	today: "Aujourd'hui",
	week: 'Cette semaine',
	later: 'Plus tard',
	noDate: 'Sans date limite',
	done: 'Échéance passée'
};

export const DUE_GROUP_ORDER: DueGroup[] = ['overdue', 'today', 'week', 'later', 'noDate', 'done'];

export const STATUS_LABELS: Record<
	SubmissionStatus,
	{ label: string; variant: 'neutral' | 'success' | 'warning' | 'info' }
> = {
	new: { label: 'À faire', variant: 'neutral' },
	draft: { label: 'Brouillon', variant: 'warning' },
	submitted: { label: 'Rendu', variant: 'success' },
	reopened: { label: 'Réouvert', variant: 'info' },
	unknown: { label: 'Statut inconnu', variant: 'neutral' }
};

export function isSubmitted(assignment: Assignment): boolean {
	return assignment.submissionStatus === 'submitted';
}

/**
 * Groupe d'échéance : un devoir non rendu dont la date est passée est « en retard » ;
 * un devoir rendu dont la date est passée part dans « Échéance passée ».
 */
export function dueGroup(assignment: Assignment, now = new Date()): DueGroup {
	const due = parseDate(assignment.dueDate);
	if (!due) return 'noDate';
	if (due.getTime() < now.getTime()) return isSubmitted(assignment) ? 'done' : 'overdue';
	if (differenceInCalendarDays(due, now) === 0) return 'today';
	if (due.getTime() <= weekEnd(now).getTime()) return 'week';
	return 'later';
}

/** Devoirs à rendre bientôt (non rendus, échéance à venir), les plus proches d'abord. */
export function upcomingAssignments(assignments: Assignment[], now = new Date()): Assignment[] {
	return assignments
		.filter((assignment) => {
			const due = parseDate(assignment.dueDate);
			return due !== null && due.getTime() >= now.getTime() && !isSubmitted(assignment);
		})
		.sort((a, b) => (a.dueDate ?? '').localeCompare(b.dueDate ?? ''));
}
