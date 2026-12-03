import { getVersion } from '@tauri-apps/api/app';
import { relaunch } from '@tauri-apps/plugin-process';

import {
	ApiError,
	checkUpdate,
	installUpdate,
	onUpdateAvailable,
	onUpdateProgress,
	toApiError
} from '#lib/api/index.js';
import type { UpdateInfo, UpdateProgress } from '#lib/api/types.js';
import { subscribe } from '#lib/utils/events.js';

import { toast } from './toast.svelte.js';

/**
 * Mises à jour de l'application : version installée, version disponible (événement
 * `update-available` du backend ou recherche manuelle), installation et progression.
 */
class UpdatesStore {
	currentVersion = $state<string | null>(null);
	info = $state.raw<UpdateInfo | null>(null);
	checking = $state(false);
	installing = $state(false);
	/** Téléchargement terminé : l'installateur prend la main et redémarre l'application. */
	downloaded = $state(false);
	progress = $state.raw<UpdateProgress | null>(null);
	error = $state.raw<ApiError | null>(null);
	/** Bandeau masqué par l'utilisateur pour cette version. */
	dismissedVersion = $state<string | null>(null);

	available = $derived(this.info?.available === true);
	progressPercent = $derived(
		this.progress?.total
			? Math.min(100, Math.round((this.progress.downloaded / this.progress.total) * 100))
			: null
	);
	showBanner = $derived(
		this.available && (this.installing || this.info?.version !== this.dismissedVersion)
	);

	#started = false;

	/** Lit la version installée et écoute les événements du backend. Renvoie l'arrêt. */
	start(): () => void {
		if (this.#started) return () => {};
		this.#started = true;
		getVersion()
			.then((version) => (this.currentVersion = version))
			.catch((error: unknown) => console.warn('Version indisponible', error));

		const stops = [
			subscribe(
				onUpdateAvailable((info) => {
					this.info = info;
				}),
				'update-available'
			),
			subscribe(
				onUpdateProgress((progress) => {
					this.progress = progress;
					if (progress.total !== null && progress.downloaded >= progress.total) {
						this.downloaded = true;
					}
				}),
				'update-progress'
			)
		];
		return () => {
			for (const stop of stops) stop();
			this.#started = false;
		};
	}

	/** Recherche manuelle (Paramètres). */
	async check(): Promise<void> {
		this.checking = true;
		this.error = null;
		try {
			this.info = await checkUpdate();
			this.currentVersion = this.info.currentVersion;
		} catch (error) {
			this.error = toApiError('check_update', error);
		} finally {
			this.checking = false;
		}
	}

	/** Télécharge et installe : l'application se ferme puis redémarre sur la nouvelle version. */
	async install(): Promise<void> {
		this.installing = true;
		this.downloaded = false;
		this.error = null;
		this.progress = null;
		try {
			await installUpdate();
		} catch (error) {
			this.error = toApiError('install_update', error);
			toast.error('Mise à jour impossible', this.error);
		} finally {
			this.installing = false;
		}
	}

	/** Redémarre l'application (si l'installateur ne l'a pas fait lui-même). */
	async restart(): Promise<void> {
		try {
			await relaunch();
		} catch (error) {
			toast.error('Redémarrage impossible', error);
		}
	}

	dismiss(): void {
		this.dismissedVersion = this.info?.version ?? null;
	}
}

export const updates = new UpdatesStore();
