import {
	ApiError,
	getSettings,
	getShortcutStatus,
	onSettingsChanged,
	saveSettings,
	toApiError
} from '#lib/api/index.js';
import type { Settings, ShortcutStatus } from '#lib/api/types.js';
import { applyAppearance, cachedSidebarPrefs } from '#lib/appearance.js';
import { DEFAULT_SIDEBAR, sidebarNav, type SidebarNav } from '#lib/components/layout/nav.js';
import { cacheCustomSites, cachedCustomSites } from '#lib/components/portal/sites.js';
import { applyTheme } from '#lib/theme.js';

/** Réglages de l'application, partagés par toute l'interface. */
class SettingsStore {
	/** `null` tant que les réglages ne sont pas chargés. */
	current = $state<Settings | null>(null);
	loading = $state(false);
	saving = $state(false);
	/** Dernière erreur de chargement ou d'enregistrement. */
	error = $state<ApiError | null>(null);
	/** État de l'enregistrement du raccourci global ; `null` tant qu'il n'est pas lu. */
	shortcut = $state<ShortcutStatus | null>(null);

	/**
	 * Barre latérale : rubriques (sites ajoutés compris) dans l'ordre choisi, rubriques visibles
	 * avec leur raccourci Ctrl+1…N et page de démarrage. Avant le chargement des réglages, celle
	 * mémorisée au dernier lancement, pour que la barre ne change pas à l'affichage.
	 */
	readonly sidebar: SidebarNav = $derived(
		sidebarNav(
			this.current ?? cachedSidebarPrefs() ?? DEFAULT_SIDEBAR,
			this.current?.customSites ?? cachedCustomSites()
		)
	);

	#listening = false;

	/** Charge les réglages depuis le backend et applique le thème et l'apparence. */
	async load(): Promise<void> {
		this.loading = true;
		this.error = null;
		try {
			this.#set(await getSettings());
			await this.#refreshShortcut();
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
	 *
	 * Les enregistrements passent l'un après l'autre, chacun sur le résultat du précédent : deux
	 * choix rapprochés (couleur puis taille du texte…) sont tous deux gardés. `patch` peut être
	 * une fonction des réglages à jour au moment de l'enregistrement (ex. déplacer une rubrique).
	 */
	update(
		patch: Partial<Settings> | ((current: Settings) => Partial<Settings>)
	): Promise<boolean> {
		const result = this.#queue.then(() => this.#save(patch));
		this.#queue = result;
		return result;
	}

	#queue: Promise<unknown> = Promise.resolve();

	async #save(
		patch: Partial<Settings> | ((current: Settings) => Partial<Settings>)
	): Promise<boolean> {
		if (!this.current) return false;
		this.saving = true;
		this.error = null;
		try {
			const changes = typeof patch === 'function' ? patch(this.current) : patch;
			this.#set(await saveSettings({ ...this.current, ...changes }));
			await this.#refreshShortcut();
			return true;
		} catch (error) {
			this.error = toApiError('save_settings', error);
			return false;
		} finally {
			this.saving = false;
		}
	}

	/** Relit si Windows a accepté le raccourci global (refusé s'il est déjà pris, par exemple). */
	async #refreshShortcut(): Promise<void> {
		try {
			this.shortcut = await getShortcutStatus();
		} catch {
			this.shortcut = null;
		}
	}

	#set(settings: Settings): void {
		this.current = settings;
		applyTheme(settings.theme);
		applyAppearance(settings);
		cacheCustomSites(settings.customSites);
	}

	async #listen(): Promise<void> {
		if (this.#listening) return;
		this.#listening = true;
		await onSettingsChanged((settings) => this.#set(settings));
	}
}

export const settings = new SettingsStore();
