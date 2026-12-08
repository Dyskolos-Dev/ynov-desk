/**
 * Sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, Support, sites ajoutés) :
 * des webviews posées par le backend au-dessus du HTML de la fenêtre principale (voir
 * `PortalView.svelte` et `src-tauri/src/portal/`).
 *
 * - Les appels au backend passent par une file : ils s'exécutent dans l'ordre d'envoi (un
 *   « masquer » ne peut pas doubler l'« afficher » qui le précède).
 * - Une webview passe au-dessus de tout le HTML : ce qui doit s'afficher par-dessus la zone
 *   d'un site (fenêtres modales, recherche Ctrl+K…) appelle `cover()`, et le site est masqué
 *   tant qu'il reste une couverture. Les notifications, elles, se rangent hors de la zone des
 *   sites (au-dessus de la barre latérale) quand un site est à l'écran (`mounted`).
 */
import { untrack } from 'svelte';

import { onPortalPageLoad, portalHide, portalHideAll } from '#lib/api/index.js';
import type { SiteId } from '#lib/api/types.js';
import { subscribe } from '#lib/utils/events.js';

class PortalStore {
	/** Site dont la page Ynov Desktop est ouverte (`PortalView` monté), sinon `null`. */
	mounted = $state<SiteId | null>(null);
	/** Page en cours de chargement, par site (événement `portal-page-load`). */
	loading = $state<Record<SiteId, boolean>>({});
	#covers = $state(0);
	/** `true` si quelque chose s'affiche par-dessus la zone des sites. */
	covered = $derived(this.#covers > 0);

	#queue: Promise<unknown> = Promise.resolve();

	/** Exécute `task` après les appels déjà en file ; rejette si `task` échoue. */
	run<T>(task: () => Promise<T>): Promise<T> {
		const result = this.#queue.then(task);
		this.#queue = result.catch(() => undefined);
		return result;
	}

	/**
	 * Déclare un élément affiché par-dessus la zone des sites : ils sont masqués jusqu'à
	 * l'appel de la fonction renvoyée (qui peut être appelée plusieurs fois sans effet).
	 */
	cover(): () => void {
		// `untrack` : appelé depuis des `$effect`, qui ne doivent pas dépendre du compteur
		// qu'ils modifient (sinon boucle « effect_update_depth_exceeded »).
		untrack(() => (this.#covers += 1));
		let released = false;
		return () => {
			if (released) return;
			released = true;
			untrack(() => (this.#covers -= 1));
		};
	}

	/** Masque le site (sans le fermer). Les erreurs sont journalisées. */
	hide(site: SiteId): Promise<void> {
		return this.run(() => portalHide(site)).catch((error: unknown) => {
			console.warn(`Site ${site} non masqué`, error);
		});
	}

	/** Masque tous les sites déjà ouverts (sans les fermer). Les erreurs sont journalisées. */
	hideAll(): Promise<void> {
		return this.run(() => portalHideAll()).catch((error: unknown) => {
			console.warn('Sites intégrés non masqués', error);
		});
	}

	/** Suit le chargement des pages ; renvoie la fonction d'arrêt. */
	start(): () => void {
		return subscribe(
			onPortalPageLoad(({ site, loading }) => {
				this.loading = { ...this.loading, [site]: loading };
			}),
			'portal-page-load'
		);
	}
}

export const portal = new PortalStore();

// Au chargement de l'interface (démarrage, rechargement de la page) : aucun site ne doit rester
// affiché par-dessus une page qui n'est pas la sienne. Premier appel de la file, avant tout
// « afficher » d'un `PortalView`.
if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) void portal.hideAll();
