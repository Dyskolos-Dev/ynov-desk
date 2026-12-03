import {
	ApiError,
	getSettings,
	onSettingsChanged,
	saveSettings,
	toApiError
} from '#lib/api/index.js';
import type { Settings } from '#lib/api/types.js';
import { applyTheme } from '#lib/theme.js';

/** Réglages de l'application, partagés par toute l'interface. */
class SettingsStore {
	/** `null` tant que les réglages ne sont pas chargés. */
	current = $state<Settings | null>(null);
	loading = $state(false);
	saving = $state(false);
	/** Dernière erreur de chargement ou d'enregistrement. */
	error = $state<ApiError | null>(null);

	#listening = false;

	/** Charge les réglages depuis le backend et applique le thème. */
	async load(): Promise<void> {
		this.loading = true;
		this.error = null;
		try {
			this.#set(await getSettings());
			await this.#listen();
		} catch (error) {
			this.error = toApiError('get_settings', error);
		} finally {
			this.loading = false;
		}
	}

	/**
	 * Enregistre une modification partielle des réglages. Renvoie `true` si l'enregistrement
	 * a réussi ; sinon l'erreur est dans `error` et les réglages restent inchangés.
	 */
	async update(patch: Partial<Settings>): Promise<boolean> {
		if (!this.current) return false;
		this.saving = true;
		this.error = null;
		try {
			this.#set(await saveSettings({ ...this.current, ...patch }));
			return true;
		} catch (error) {
			this.error = toApiError('save_settings', error);
			return false;
		} finally {
			this.saving = false;
		}
	}

	#set(settings: Settings): void {
		this.current = settings;
		applyTheme(settings.theme);
	}

	async #listen(): Promise<void> {
		if (this.#listening) return;
		this.#listening = true;
		await onSettingsChanged((settings) => this.#set(settings));
	}
}

export const settings = new SettingsStore();
