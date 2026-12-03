import { getCurrentWindow } from '@tauri-apps/api/window';

import type { Theme } from '#lib/api/types.js';

/** Clé localStorage lue par le script de `src/app.html` avant le premier rendu. */
export const THEME_STORAGE_KEY = 'ynov-desk:theme';

const darkQuery = (): MediaQueryList => window.matchMedia('(prefers-color-scheme: dark)');

let stopFollowingSystem: (() => void) | null = null;

function setDarkClass(dark: boolean): void {
	document.documentElement.classList.toggle('dark', dark);
}

/**
 * Applique le thème à l'interface et à la barre de titre Windows, et le mémorise pour le
 * prochain démarrage. En mode `system`, suit les changements de thème de Windows.
 */
export function applyTheme(theme: Theme): void {
	stopFollowingSystem?.();
	stopFollowingSystem = null;

	if (theme === 'system') {
		const query = darkQuery();
		setDarkClass(query.matches);
		const onChange = (event: MediaQueryListEvent) => setDarkClass(event.matches);
		query.addEventListener('change', onChange);
		stopFollowingSystem = () => query.removeEventListener('change', onChange);
	} else {
		setDarkClass(theme === 'dark');
	}

	try {
		localStorage.setItem(THEME_STORAGE_KEY, theme);
	} catch {
		// Stockage indisponible : le thème sera simplement réappliqué au chargement des réglages.
	}

	// Barre de titre native : `null` = suivre Windows.
	getCurrentWindow()
		.setTheme(theme === 'system' ? null : theme)
		.catch((error: unknown) => console.warn('Thème de la fenêtre non appliqué', error));
}
