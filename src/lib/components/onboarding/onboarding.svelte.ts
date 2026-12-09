import { settings } from '#lib/stores/settings.svelte.js';

/**
 * Copie locale de « assistant terminé », pour décider avant le chargement des réglages s'il faut
 * afficher l'application (cas courant, sans attendre) ou attendre de savoir s'il faut l'assistant.
 */
const STORAGE_KEY = 'ynov-desk:onboarded';

function cachedCompleted(): boolean {
	try {
		return localStorage.getItem(STORAGE_KEY) === '1';
	} catch {
		return false;
	}
}

function cacheCompleted(): void {
	try {
		localStorage.setItem(STORAGE_KEY, '1');
	} catch {
		// Stockage indisponible : on attendra simplement les réglages au prochain lancement.
	}
}

/**
 * Assistant de configuration (premier lancement, ou relancé depuis Paramètres). Il s'affiche
 * en plein écran à la place de l'application tant que `visible` vaut `true`.
 */
class OnboardingStore {
	/** Relancé depuis Paramètres alors qu'il était déjà terminé. */
	#replay = $state(false);
	/** Terminé pendant cette session (même si l'enregistrement a échoué). */
	#dismissed = $state(false);
	#cached = cachedCompleted();

	/** Afficher l'assistant. */
	readonly visible = $derived(
		this.#replay ||
			(!this.#dismissed && settings.current !== null && !settings.current.onboardingCompleted)
	);

	/**
	 * Réglages pas encore chargés et rien ne dit que l'assistant a déjà été terminé : on attend
	 * avant d'afficher l'application (pas d'éclair de l'interface avant l'assistant).
	 */
	readonly deciding = $derived(
		!this.#cached && settings.current === null && settings.error === null
	);

	constructor() {
		$effect.root(() => {
			$effect(() => {
				if (settings.current?.onboardingCompleted && !this.#cached) {
					this.#cached = true;
					cacheCompleted();
				}
			});
		});
	}

	/** Relance l'assistant (Paramètres). */
	start(): void {
		this.#replay = true;
	}

	/** Termine l'assistant et l'enregistre ; l'application s'affiche même si l'enregistrement échoue. */
	async finish(): Promise<void> {
		this.#dismissed = true;
		this.#replay = false;
		if (!settings.current?.onboardingCompleted) {
			await settings.update({ onboardingCompleted: true });
		}
	}
}

export const onboarding = new OnboardingStore();
