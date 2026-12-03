import { openPath, openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';

import { toast } from '#lib/stores/toast.svelte.js';

/** Ouvre une adresse dans le navigateur par défaut. */
export async function openExternal(url: string | null | undefined): Promise<void> {
	if (!url) return;
	try {
		await openUrl(url);
	} catch (error) {
		toast.error("Impossible d'ouvrir le lien", error);
	}
}

/** Ouvre un fichier local avec l'application associée. */
export async function openLocalFile(path: string): Promise<void> {
	try {
		await openPath(path);
	} catch (error) {
		toast.error("Impossible d'ouvrir le fichier", error);
	}
}

/** Affiche un fichier local dans l'Explorateur. */
export async function revealLocalFile(path: string): Promise<void> {
	try {
		await revealItemInDir(path);
	} catch (error) {
		toast.error("Impossible d'afficher le fichier", error);
	}
}
