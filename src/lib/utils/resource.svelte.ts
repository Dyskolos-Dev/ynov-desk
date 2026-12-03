import { ApiError, isNotAuthenticated } from '#lib/api/index.js';

import { asApiError } from './errors.js';

/**
 * Donnée chargée depuis le backend : valeur, chargement, erreur.
 *
 * - `load()` ne relance pas un chargement en cours et garde la valeur précédente pendant
 *   un rechargement (pas de clignotement) ;
 * - seule la réponse au dernier appel est retenue (pas de course entre deux chargements) ;
 * - `ensure(maxAgeMs)` ne recharge que si la donnée est absente ou trop ancienne.
 */
export class Resource<T> {
	/** Dernière valeur reçue (`$state.raw` : remplacée en bloc, jamais modifiée en place). */
	data = $state.raw<T | null>(null);
	error = $state.raw<ApiError | null>(null);
	loading = $state(false);
	/** Date du dernier chargement réussi. */
	loadedAt = $state<number | null>(null);

	/** `true` pendant le tout premier chargement (squelettes) ; `false` pendant un rechargement. */
	readonly initialLoading = $derived(this.loading && this.data === null);

	readonly #command: string;
	readonly #fetcher: () => Promise<T>;
	readonly #onNotAuthenticated: (() => void) | undefined;
	#pending: Promise<void> | null = null;
	#generation = 0;

	/**
	 * @param command nom de la commande Tauri (pour les messages d'erreur)
	 * @param fetcher fonction typée de `#lib/api`
	 * @param onNotAuthenticated appelée quand le backend signale une session expirée
	 */
	constructor(command: string, fetcher: () => Promise<T>, onNotAuthenticated?: () => void) {
		this.#command = command;
		this.#fetcher = fetcher;
		this.#onNotAuthenticated = onNotAuthenticated;
	}

	load(): Promise<void> {
		if (this.#pending) return this.#pending;
		const generation = ++this.#generation;
		this.loading = true;
		this.#pending = this.#fetcher()
			.then((value) => {
				if (generation !== this.#generation) return;
				this.data = value;
				this.error = null;
				this.loadedAt = Date.now();
			})
			.catch((error: unknown) => {
				if (generation !== this.#generation) return;
				this.error = asApiError(error, this.#command);
				if (isNotAuthenticated(this.error)) this.#onNotAuthenticated?.();
			})
			.finally(() => {
				if (generation !== this.#generation) return;
				this.loading = false;
				this.#pending = null;
			});
		return this.#pending;
	}

	/** Charge si la donnée est absente, en erreur ou plus vieille que `maxAgeMs`. */
	ensure(maxAgeMs = 5 * 60_000): Promise<void> {
		if (this.#pending) return this.#pending;
		const fresh =
			this.error === null && this.loadedAt !== null && Date.now() - this.loadedAt < maxAgeMs;
		return fresh ? Promise.resolve() : this.load();
	}

	/** Oublie la donnée (ex. après une déconnexion) et ignore un chargement en cours. */
	reset(): void {
		this.#generation += 1;
		this.#pending = null;
		this.data = null;
		this.error = null;
		this.loading = false;
		this.loadedAt = null;
	}
}
