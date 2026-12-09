/**
 * Sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés) :
 * des webviews posées par le backend au-dessus du HTML de la fenêtre principale (voir
 * `PortalView.svelte` et `src-tauri/src/portal/`).
 *
 * - Les appels au backend passent par une file : ils s'exécutent dans l'ordre d'envoi (un
 *   « masquer » ne peut pas doubler l'« afficher » qui le précède).
 * - Une webview passe au-dessus de tout le HTML : ce qui doit s'afficher par-dessus la zone
 *   d'un site (fenêtres modales, recherche Ctrl+K…) appelle `cover()`, et le site est masqué
 *   tant qu'il reste une couverture. Les notifications, elles, se rangent hors de la zone des
 *   sites (au-dessus de la barre latérale) quand un site est à l'écran (`mounted`).
 * - Messagerie et Teams : leur nombre de messages non lus (`unread`) est lu par le backend dans
 *   leur page, même masquée (voir `src-tauri/src/portal/unread.rs`).
 */
import { untrack } from 'svelte';

import {
	onPortalPageLoad,
	onPortalUnread,
	portalHide,
	portalHideAll,
	portalUnreadCounts
} from '#lib/api/index.js';
import type { SiteId } from '#lib/api/types.js';
import { subscribe } from '#lib/utils/events.js';

class PortalStore {
	/** Site dont la page Ynov Desktop est ouverte (`PortalView` monté), sinon `null`. */
	mounted = $state<SiteId | null>(null);
	/** Page en cours de chargement, par site (événement `portal-page-load`). */
	loading = $state<Record<SiteId, boolean>>({});
	/** Messages non lus par site (Messagerie, Teams) ; absent : aucun (événement `portal-unread`). */
	unread = $state<Partial<Record<SiteId, number>>>({});
	/** Nombre d'événements `portal-unread` reçus : une réponse plus ancienne ne les écrase pas. */
	#unreadEvents = 0;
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

	/** Nombre de messages non lus du site (0 s'il n'en a pas ou n'est pas compté). */
	unreadCount(site: SiteId): number {
		return this.unread[site] ?? 0;
	}

	/** Suit le chargement des pages et les messages non lus ; renvoie la fonction d'arrêt. */
	start(): () => void {
		const stops = [
			subscribe(
				onPortalPageLoad(({ site, loading }) => {
					this.loading = { ...this.loading, [site]: loading };
				}),
				'portal-page-load'
			),
			subscribe(
				onPortalUnread(({ counts }) => {
					this.#unreadEvents += 1;
					this.unread = counts;
				}),
				'portal-unread'
			)
		];
		// Nombres déjà lus (rechargement de l'interface) ; un événement reçu entre-temps est plus
		// récent que cette réponse.
		const events = this.#unreadEvents;
		portalUnreadCounts()
			.then(({ counts }) => {
				if (this.#unreadEvents === events) this.unread = counts;
			})
			.catch((error: unknown) =>
				console.warn('Nombres de messages non lus indisponibles', error)
			);
		return () => {
			for (const stop of stops) stop();
		};
	}
}

export const portal = new PortalStore();

// Au chargement de l'interface (démarrage, rechargement de la page) : aucun site ne doit rester
// affiché par-dessus une page qui n'est pas la sienne. Premier appel de la file, avant tout
// « afficher » d'un `PortalView`.
if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) void portal.hideAll();
