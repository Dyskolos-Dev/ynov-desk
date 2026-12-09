/**
 * Données partagées entre les pages (accueil, cours, devoirs, notes, recherche Ctrl+K) :
 * chargées une fois, gardées en mémoire et rechargées à la demande.
 */
import {
	hyperplanningGrades as fetchHyperplanningGrades,
	listAssignments,
	listCourses,
	listGrades,
	listNotifications,
	onHyperplanningGrades,
	type ApiError,
	type HyperplanningGrades
} from '#lib/api/index.js';
import { asApiError } from '#lib/utils/errors.js';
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

/**
 * Notes Hyperplanning : le relevé gardé en base s'affiche tout de suite (`ensure`), puis la page
 * Hyperplanning est relue (`refresh`, jusqu'à une minute). Les lectures faites en arrière-plan
 * arrivent par l'événement `hyperplanning-grades`.
 */
class HyperplanningGradesStore {
	data = $state.raw<HyperplanningGrades | null>(null);
	error = $state.raw<ApiError | null>(null);
	/** Lecture de la page Hyperplanning en cours. */
	refreshing = $state(false);
	/** Date de la dernière relecture demandée depuis le lancement. */
	refreshedAt = $state<number | null>(null);

	#listening = false;
	#loading: Promise<void> | null = null;
	#refreshing: Promise<void> | null = null;

	#listen() {
		if (this.#listening) return;
		this.#listening = true;
		void onHyperplanningGrades((grades) => {
			this.data = grades;
			this.error = null;
		}).catch(() => {
			this.#listening = false;
		});
	}

	/** Relevé connu (sans relire la page), chargé une fois. */
	ensure(): Promise<void> {
		this.#listen();
		if (this.data) return Promise.resolve();
		this.#loading ??= fetchHyperplanningGrades(false)
			.then((grades) => {
				// Une relecture terminée entre-temps a la priorité.
				this.data ??= grades;
				this.error = null;
			})
			.catch((error: unknown) => {
				this.error = asApiError(error, 'hyperplanning_grades');
			})
			.finally(() => {
				this.#loading = null;
			});
		return this.#loading;
	}

	/** Relit la page Hyperplanning (une seule lecture à la fois). */
	refresh(): Promise<void> {
		this.#listen();
		if (this.#refreshing) return this.#refreshing;
		this.refreshing = true;
		this.#refreshing = fetchHyperplanningGrades(true)
			.then((grades) => {
				this.data = grades;
				this.error = null;
			})
			.catch((error: unknown) => {
				this.error = asApiError(error, 'hyperplanning_grades');
			})
			.finally(() => {
				this.refreshing = false;
				this.refreshedAt = Date.now();
				this.#refreshing = null;
			});
		return this.#refreshing;
	}

	/**
	 * Relit la page si le relevé date de plus de `maxAgeMs` (ou n'a jamais été lu) et qu'aucune
	 * relecture n'a été demandée depuis : pour l'accueil, sans relire à chaque visite.
	 */
	async refreshIfStale(maxAgeMs: number): Promise<void> {
		await this.ensure();
		const data = this.data;
		if (!data || data.status === 'notConfigured') return;
		if (this.refreshedAt !== null && Date.now() - this.refreshedAt < maxAgeMs) return;
		const fetchedAt = data.fetchedAt ? Date.parse(data.fetchedAt) : Number.NaN;
		if (Number.isFinite(fetchedAt) && Date.now() - fetchedAt < maxAgeMs) return;
		await this.refresh();
	}
}

export const hyperplanningGrades = new HyperplanningGradesStore();
