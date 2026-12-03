import {
	ApiError,
	authStatus,
	extranetLogin,
	extranetLogout,
	moodleLogin,
	moodleLogout,
	toApiError
} from '#lib/api/index.js';
import type { AuthState, Credentials } from '#lib/api/types.js';

/** État de connexion à Moodle et à l'extranet, partagé par toute l'interface. */
class SessionStore {
	auth = $state<AuthState>({ moodle: null, extranet: null });
	/** `true` une fois le premier `refresh` terminé (avec ou sans erreur). */
	ready = $state(false);
	busy = $state(false);
	error = $state<ApiError | null>(null);

	moodleConnected = $derived(this.auth.moodle !== null);
	extranetConnected = $derived(this.auth.extranet !== null);

	/** Relit l'état de connexion depuis le backend. */
	async refresh(): Promise<void> {
		await this.#run('auth_status', async () => {
			this.auth = await authStatus();
		});
		this.ready = true;
	}

	loginMoodle(): Promise<boolean> {
		return this.#run('moodle_login', async () => {
			const moodle = await moodleLogin();
			this.auth = { ...this.auth, moodle };
		});
	}

	logoutMoodle(): Promise<boolean> {
		return this.#run('moodle_logout', async () => {
			await moodleLogout();
			this.auth = { ...this.auth, moodle: null };
		});
	}

	loginExtranet(credentials: Credentials | null = null): Promise<boolean> {
		return this.#run('extranet_login', async () => {
			const extranet = await extranetLogin(credentials);
			this.auth = { ...this.auth, extranet };
		});
	}

	logoutExtranet(): Promise<boolean> {
		return this.#run('extranet_logout', async () => {
			await extranetLogout();
			this.auth = { ...this.auth, extranet: null };
		});
	}

	async #run(command: string, action: () => Promise<void>): Promise<boolean> {
		this.busy = true;
		this.error = null;
		try {
			await action();
			return true;
		} catch (error) {
			this.error = toApiError(command, error);
			return false;
		} finally {
			this.busy = false;
		}
	}
}

export const session = new SessionStore();
