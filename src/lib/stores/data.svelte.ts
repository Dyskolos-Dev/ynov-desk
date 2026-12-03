/**
 * Données partagées entre les pages (accueil, cours, devoirs, notes, recherche Ctrl+K) :
 * chargées une fois, gardées en mémoire et rechargées à la demande.
 */
import { listAssignments, listCourses, listGrades, listNotifications } from '#lib/api/index.js';
import { Resource } from '#lib/utils/resource.svelte.js';

import { session } from './session.svelte.js';

/** Une session expirée côté backend : on relit l'état de connexion. */
const onExpired = () => void session.refresh();

export const courses = new Resource('list_courses', listCourses, onExpired);
export const assignments = new Resource('list_assignments', listAssignments, onExpired);
export const notifications = new Resource('list_notifications', listNotifications, onExpired);
export const moodleGrades = new Resource('list_grades', () => listGrades(null), onExpired);

const byService: Record<'moodle', Resource<unknown>[]> = {
	moodle: [courses, assignments, notifications, moodleGrades]
};

/** Oublie les données d'un service (après une déconnexion). */
export function resetService(service: 'moodle'): void {
	for (const resource of byService[service]) resource.reset();
}
