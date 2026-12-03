import type { UnlistenFn } from '@tauri-apps/api/event';

/**
 * Branche un écouteur d'événement Tauri (`onXxx(handler)` de `#lib/api`) et renvoie une
 * fonction d'arrêt utilisable tout de suite, même si l'abonnement n'est pas encore établi.
 * Hors de Tauri (navigateur seul), l'échec est simplement journalisé.
 */
export function subscribe(start: Promise<UnlistenFn>, label: string): () => void {
	let disposed = false;
	let unlisten: UnlistenFn | null = null;
	start
		.then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		})
		.catch((error: unknown) => console.warn(`${label} : écoute impossible`, error));
	return () => {
		disposed = true;
		unlisten?.();
	};
}
