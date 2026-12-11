<script lang="ts">
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import House from '@lucide/svelte/icons/house';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import { onMount, untrack, type Snippet } from 'svelte';

	import {
		ApiError,
		portalNavigateHome,
		portalOpenExternal,
		portalReload,
		portalSetBounds,
		portalShow,
		toApiError
	} from '#lib/api/index.js';
	import type { PortalBounds, SiteId } from '#lib/api/types.js';
	import { Button, ErrorState, Spinner } from '#lib/components/ui/index.js';
	import { portal } from '#lib/stores/portal.svelte.js';
	import { toast } from '#lib/stores/toast.svelte.js';

	/**
	 * Site intégré (extranet, Hyperplanning, messagerie, site ajouté…) affiché dans la zone de ce
	 * composant.
	 *
	 * Le site est une webview du backend posée au-dessus du HTML : le composant mesure la zone
	 * qui lui revient (sous sa barre d'outils) et la transmet à chaque changement (taille de la
	 * fenêtre, barre latérale, bandeau de mise à jour…). Le site est masqué, sans être fermé,
	 * quand le composant disparaît (autre page) ou qu'un élément le recouvre (`portal.cover()`).
	 */
	interface Props {
		/** Identifiant du site (`extranet`, `mail`, `custom-…`). */
		site: SiteId;
		/** Nom du site, ex. « l'extranet » (messages et lecteurs d'écran). */
		name: string;
		/** Début de la barre d'outils (titre de la page…). */
		header?: Snippet;
		/** Boutons ajoutés avant ceux du site. */
		actions?: Snippet;
	}

	let { site, name, header, actions }: Props = $props();

	let host: HTMLDivElement | undefined = $state();
	let bounds = $state<PortalBounds | null>(null);
	let error = $state<ApiError | null>(null);

	/** Ce qui a été demandé au backend (pour n'envoyer que les changements). */
	let shown = false;
	let sentBounds: PortalBounds | null = null;

	const visible = $derived(
		bounds !== null &&
			bounds.width >= 1 &&
			bounds.height >= 1 &&
			!portal.covered &&
			error === null
	);

	function sameBounds(a: PortalBounds | null, b: PortalBounds | null): boolean {
		return (
			a !== null &&
			b !== null &&
			a.x === b.x &&
			a.y === b.y &&
			a.width === b.width &&
			a.height === b.height
		);
	}

	/** Zone intérieure de `host` (sans sa bordure), en pixels CSS depuis le haut de la fenêtre. */
	function measure() {
		if (!host) return;
		const rect = host.getBoundingClientRect();
		const next: PortalBounds = {
			x: Math.round(rect.left + host.clientLeft),
			y: Math.round(rect.top + host.clientTop),
			width: host.clientWidth,
			height: host.clientHeight
		};
		if (!sameBounds(bounds, next)) bounds = next;
	}

	/** Au plus une mesure par image, quelle que soit la source du changement. */
	let frame = 0;
	function scheduleMeasure() {
		if (frame) return;
		frame = requestAnimationFrame(() => {
			frame = 0;
			measure();
		});
	}

	function fail(command: string, cause: unknown) {
		shown = false;
		sentBounds = null;
		error = toApiError(command, cause);
	}

	/** Aligne le backend sur l'état voulu : affiché dans `target`, ou masqué. */
	function sync(want: boolean, target: PortalBounds | null) {
		if (want && target) {
			if (!shown) {
				shown = true;
				sentBounds = target;
				portal
					.run(() => portalShow(site, target))
					.catch((cause: unknown) => {
						fail('portal_show', cause);
					});
			} else if (!sameBounds(sentBounds, target)) {
				sentBounds = target;
				portal
					.run(() => portalSetBounds(site, target))
					.catch((cause: unknown) => {
						console.warn(`Site ${site} non redimensionné`, cause);
					});
			}
		} else if (shown) {
			shown = false;
			sentBounds = null;
			void portal.hide(site);
		}
	}

	$effect(() => {
		const want = visible;
		const target = bounds;
		untrack(() => sync(want, target));
	});

	onMount(() => {
		portal.mounted = site;
		measure();
		// Taille de la zone (fenêtre, barre latérale, bandeau au-dessus, barre d'outils sur deux
		// lignes…) et taille de la fenêtre.
		const observer = new ResizeObserver(scheduleMeasure);
		if (host) observer.observe(host);
		window.addEventListener('resize', scheduleMeasure);
		// Taille du texte et densité (attributs de <html>, voir `#lib/appearance.ts`) : elles
		// déplacent la zone (marges, barre d'outils) même quand sa taille ne change pas.
		const appearance = new MutationObserver(scheduleMeasure);
		appearance.observe(document.documentElement, {
			attributes: true,
			attributeFilter: ['data-text-size', 'data-density']
		});
		return () => {
			appearance.disconnect();
			observer.disconnect();
			window.removeEventListener('resize', scheduleMeasure);
			if (frame) cancelAnimationFrame(frame);
			if (portal.mounted === site) portal.mounted = null;
			sync(false, null);
		};
	});

	async function act(command: string, action: () => Promise<void>, failure: string) {
		try {
			await portal.run(action);
		} catch (cause) {
			toast.error(failure, toApiError(command, cause));
		}
	}

	function retry() {
		error = null;
	}

	const tools = [
		{
			label: "Retour à l'accueil du site",
			icon: House,
			command: 'portal_navigate_home',
			run: () => portalNavigateHome(site),
			failure: "Retour à l'accueil impossible",
			needsSite: true
		},
		{
			label: 'Recharger',
			icon: RotateCw,
			command: 'portal_reload',
			run: () => portalReload(site),
			failure: 'Rechargement impossible',
			needsSite: true
		},
		{
			label: 'Ouvrir dans le navigateur',
			icon: ExternalLink,
			command: 'portal_open_external',
			run: () => portalOpenExternal(site),
			failure: 'Ouverture dans le navigateur impossible',
			needsSite: false
		}
	];

	const loading = $derived(portal.loading[site] ?? false);
</script>

<div class="flex min-h-0 flex-1 flex-col">
	<div class="mb-4 flex min-h-10 flex-wrap items-center gap-x-4 gap-y-2">
		<div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-2">
			{@render header?.()}
			{#if loading && visible}
				<Spinner size="sm" class="text-muted" label="Chargement de la page" />
			{/if}
		</div>
		<!-- Barre d'outils en pilule : boutons du site et actions de la page. -->
		<div class="flex shrink-0 items-center gap-0.5 rounded-pill bg-surface p-1 shadow-card">
			{@render actions?.()}
			{#each tools as tool (tool.label)}
				<!-- Libellés visibles à partir de 1024 px de large, sinon icône + infobulle. -->
				<Button
					variant="ghost"
					size="sm"
					title={tool.label}
					aria-label={tool.label}
					disabled={tool.needsSite && error !== null}
					onclick={() => void act(tool.command, tool.run, tool.failure)}
				>
					<tool.icon size={15} aria-hidden="true" />
					<span class="hidden lg:inline">{tool.label}</span>
				</Button>
			{/each}
		</div>
	</div>

	<!-- Zone recouverte par la webview du site : ce contenu n'est visible que dessous. -->
	<div
		bind:this={host}
		class="relative min-h-0 flex-1 overflow-hidden border border-border bg-surface shadow-card"
		role="region"
		aria-label="Site intégré : {name}"
		aria-busy={loading}
	>
		{#if error}
			<div class="flex h-full items-center justify-center">
				<ErrorState {error} onretry={retry} />
			</div>
		{:else}
			<div class="flex h-full flex-col items-center justify-center gap-3 text-sm text-muted">
				<Spinner size="lg" class="text-primary" label="Chargement de {name}" />
				<p>Chargement de {name}…</p>
			</div>
		{/if}
	</div>
</div>
