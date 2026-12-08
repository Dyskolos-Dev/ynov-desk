import {
	ApiError,
	authStatus,
	moodleLogin,
	moodleLogout,
	onAuthChanged,
	toApiError
} from '#lib/api/index.js';
import type { AuthState } from '#lib/api/types.js';
import { subscribe } from '#lib/utils/events.js';

import { toast } from './toast.svelte.js';

/** Relecture de l'état de connexion au retour sur la fenêtre, au plus une fois par période. */
const FOCUS_REFRESH_MS = 30_000;

/**
 * Service auquel on se connecte depuis Ynov Desktop. L'extranet et Hyperplanning n'en font pas
 * partie : ils s'affichent dans l'application et l'on s'y connecte sur le site lui-même.
 */
export type LoginService = 'moodle';

/** État de connexion à Moodle, partagé par toute l'interface. */
class SessionStore {
	auth = $state<AuthState>({ moodle: null, extranet: null });
	/** `true` une fois le premier `refresh` terminé (avec ou sans erreur). */
	ready = $state(false);
	busy = $state(false);
	/** Service dont la connexion ou la déconnexion est en cours. */
	pending = $state<LoginService | null>(null);
	error = $state<ApiError | null>(null);

	moodleConnected = $derived(this.auth.moodle !== null);

	#lastRefresh = 0;
	#refreshing: Promise<void> | null = null;

	isConnected(service: LoginService): boolean {
		return service === 'moodle' && this.moodleConnected;
	}

	/** Relit l'état de connexion depuis le backend. */
	refresh(): Promise<void> {
		this.#refreshing ??= (async () => {
			try {
				this.auth = await authStatus();
				this.error = null;
			} catch (error) {
				this.error = toApiError('auth_status', error);
			} finally {
				this.#lastRefresh = Date.now();
				this.ready = true;
				this.#refreshing = null;
			}
		})();
		return this.#refreshing;
	}

	/**
	 * Suit l'état de connexion : événement `auth-changed` du backend (connexion, déconnexion,
	 * expiration), plus une relecture quand la fenêtre reprend le focus. Renvoie la fonction
	 * d'arrêt.
	 */
	watch(): () => void {
		const stopListening = subscribe(
			onAuthChanged((state) => {
				this.auth = state;
				this.#lastRefresh = Date.now();
				this.ready = true;
			}),
			'auth-changed'
		);
		const onFocus = () => {
			if (Date.now() - this.#lastRefresh > FOCUS_REFRESH_MS) void this.refresh();
		};
		window.addEventListener('focus', onFocus);
		return () => {
			stopListening();
			window.removeEventListener('focus', onFocus);
		};
	}

	/** Connexion par la fenêtre SSO de Moodle. */
	login(service: LoginService): Promise<boolean> {
		return this.#run(service, 'moodle_login', async () => {
			const moodle = await moodleLogin();
			this.auth = { ...this.auth, moodle };
			toast.success('Connecté à Moodle', { message: moodle.fullName ?? moodle.username });
		});
	}

	logout(service: LoginService): Promise<boolean> {
		return this.#run(service, 'moodle_logout', async () => {
			await moodleLogout();
			this.auth = { ...this.auth, moodle: null };
			toast.info('Déconnecté de Moodle');
		});
	}

	async #run(
		service: LoginService,
		command: string,
		action: () => Promise<void>
	): Promise<boolean> {
		this.busy = true;
		this.pending = service;
		this.error = null;
		try {
			await action();
			return true;
		} catch (error) {
			this.error = toApiError(command, error);
			const title = command.endsWith('logout')
				? 'Déconnexion de Moodle impossible'
				: 'Connexion à Moodle impossible';
			toast.error(title, this.error, service);
			return false;
		} finally {
			this.busy = false;
			this.pending = null;
		}
	}
}

export const session = new SessionStore();
