import { onSyncProgress, syncCourseFiles } from '#lib/api/index.js';
import type { SyncProgress, SyncStatus } from '#lib/api/types.js';
import { subscribe } from '#lib/utils/events.js';
import { plural } from '#lib/utils/format.js';

import { toast } from './toast.svelte.js';

/** Synchronisation des fichiers d'un cours en cours ou terminée. */
export interface CourseSync {
	status: SyncStatus;
	currentFile: string | null;
}

/**
 * Synchronisations des fichiers de cours, suivies par l'événement `sync-progress`.
 * L'état survit à la navigation : on peut quitter la page du cours pendant la synchro.
 */
class SyncStore {
	byCourse = $state<Record<number, CourseSync>>({});

	#started = false;

	start(): () => void {
		if (this.#started) return () => {};
		this.#started = true;
		const stop = subscribe(
			onSyncProgress((progress: SyncProgress) => {
				this.byCourse[progress.courseId] = {
					status: progress.status,
					currentFile: progress.currentFile
				};
			}),
			'sync-progress'
		);
		return () => {
			stop();
			this.#started = false;
		};
	}

	isRunning(courseId: number): boolean {
		return this.byCourse[courseId]?.status.state === 'running';
	}

	/** Lance la synchronisation ; renvoie `true` si elle s'est terminée sans erreur. */
	async run(courseId: number, courseName: string): Promise<boolean> {
		if (this.isRunning(courseId)) return false;
		this.byCourse[courseId] = {
			status: {
				state: 'running',
				startedAt: new Date().toISOString(),
				finishedAt: null,
				itemsTotal: 0,
				itemsDone: 0,
				message: null
			},
			currentFile: null
		};
		try {
			const status = await syncCourseFiles(courseId);
			this.byCourse[courseId] = { status, currentFile: null };
			if (status.state === 'error') {
				toast.error(`Synchronisation de « ${courseName} » incomplète`, {
					kind: 'internal',
					message: status.message ?? "Certains fichiers n'ont pas pu être téléchargés."
				});
				return false;
			}
			toast.success('Fichiers synchronisés', {
				message:
					status.itemsTotal > 0
						? `${courseName} : ${plural(status.itemsDone, 'fichier')} à jour.`
						: `${courseName} : aucun fichier à télécharger.`
			});
			return true;
		} catch (error) {
			delete this.byCourse[courseId];
			toast.error('Synchronisation impossible', error, 'moodle');
			return false;
		}
	}
}

export const sync = new SyncStore();
