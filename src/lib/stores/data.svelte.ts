/**
 * Données partagées entre les pages (accueil, cours, devoirs, notes, recherche Ctrl+K) :
 * chargées une fois, gardées en mémoire et rechargées à la demande.
 */
import {
	extranetAbsences,
	extranetGrades,
	extranetProfile,
	listAssignments,
	listCourses,
	listGrades,
	listNotifications
} from '#lib/api/index.js';
import type { AuthService } from '#lib/api/types.js';
import { Resource } from '#lib/utils/resource.svelte.js';

import { session } from './session.svelte.js';

/** Une session expirée côté backend : on relit l'état de connexion. */
const onExpired = () => void session.refresh();

export const courses = new Resource('list_courses', listCourses, onExpired);
export const assignments = new Resource('list_assignments', listAssignments, onExpired);
export const notifications = new Resource('list_notifications', listNotifications, onExpired);
export const moodleGrades = new Resource('list_grades', () => listGrades(null), onExpired);

export const extranetGradeList = new Resource('extranet_grades', extranetGrades, onExpired);
export const absences = new Resource('extranet_absences', extranetAbsences, onExpired);
export const profile = new Resource('extranet_profile', extranetProfile, onExpired);

const byService: Record<AuthService, Resource<unknown>[]> = {
	moodle: [courses, assignments, notifications, moodleGrades],
	extranet: [extranetGradeList, absences, profile]
};

/** Oublie les données d'un service (après une déconnexion). */
export function resetService(service: AuthService): void {
	for (const resource of byService[service]) resource.reset();
}
