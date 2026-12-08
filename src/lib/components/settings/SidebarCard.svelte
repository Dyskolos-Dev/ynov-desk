<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import Eye from '@lucide/svelte/icons/eye';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import { tick } from 'svelte';

	import type { Settings } from '#lib/api/types.js';
	import {
		DEFAULT_SIDEBAR,
		defaultOrder,
		SETTINGS_NAV,
		sidebarNav,
		type NavRoute,
		type SidebarEntry
	} from '#lib/components/layout/nav.js';
	import { Button, Card } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	/**
	 * Paramètres → Barre latérale : ordre des rubriques (boutons Monter / Descendre), rubriques
	 * masquées et page ouverte au lancement. Les raccourcis Ctrl+1…N suivent l'ordre des
	 * rubriques visibles. Chaque modification est enregistrée et appliquée aussitôt.
	 */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const id = $props.id();

	const nav = $derived(settings.sidebar);
	const visibleCount = $derived(nav.entries.filter((entry) => !entry.hidden).length);
	const keys = $derived(new Map(nav.visible.map((item) => [item.route, item.key])));

	const isDefault = $derived(
		current.sidebarOrder.join() === defaultOrder(current.customSites).join() &&
			current.hiddenNavItems.length === 0 &&
			current.startPage === DEFAULT_SIDEBAR.startPage
	);

	/** Pages proposées au lancement : les rubriques visibles, puis Paramètres. */
	const startOptions = $derived([...nav.visible, SETTINGS_NAV]);

	/** Identifiant du bouton Monter (`up`) ou Descendre (`down`) d'une rubrique. */
	const moveId = (direction: 'up' | 'down', route: string) => `${id}-${direction}-${route}`;

	async function move(entry: SidebarEntry, offset: -1 | 1) {
		// Calculé sur les réglages à jour : plusieurs clics rapides déplacent d'autant de rangs.
		const saved = await settings.update((latest) => {
			const order: string[] = sidebarNav(latest, latest.customSites).entries.map(
				(item) => item.route
			);
			const from = order.indexOf(entry.route);
			const to = from + offset;
			if (from < 0 || to < 0 || to >= order.length) return {};
			[order[from], order[to]] = [order[to] ?? entry.route, entry.route];
			return { sidebarOrder: order };
		});
		if (!saved) return;
		// Arrivé en haut ou en bas, le bouton utilisé se désactive : le focus passe à l'autre.
		await tick();
		const index = settings.sidebar.entries.findIndex((item) => item.route === entry.route);
		const atEdge = offset < 0 ? index === 0 : index === settings.sidebar.entries.length - 1;
		if (atEdge)
			document.getElementById(moveId(offset < 0 ? 'down' : 'up', entry.route))?.focus();
	}

	function toggle(entry: SidebarEntry) {
		void settings.update((latest) => ({
			hiddenNavItems: latest.hiddenNavItems.includes(entry.route)
				? latest.hiddenNavItems.filter((route) => route !== entry.route)
				: [...latest.hiddenNavItems, entry.route]
		}));
	}

	function setStartPage(route: NavRoute) {
		if (route !== current.startPage) void settings.update({ startPage: route });
	}

	function reset() {
		void settings.update((latest) => ({
			sidebarOrder: defaultOrder(latest.customSites),
			hiddenNavItems: [],
			startPage: DEFAULT_SIDEBAR.startPage
		}));
	}
</script>

<Card
	title="Barre latérale"
	description="Ordre des rubriques et des sites, rubriques affichées et page ouverte au lancement. Ctrl+1, Ctrl+2… suivent l'ordre des rubriques affichées."
>
	{#snippet actions()}
		<Button variant="secondary" size="sm" disabled={isDefault} onclick={reset}>
			<RotateCcw size={14} aria-hidden="true" />
			Réinitialiser
		</Button>
	{/snippet}

	<div class="space-y-5">
		<ul
			class="divide-y divide-border rounded-control border border-border"
			aria-label="Rubriques"
		>
			{#each nav.entries as entry, index (entry.route)}
				{@const key = keys.get(entry.route)}
				{@const lastVisible = !entry.hidden && visibleCount === 1}
				<li class="flex items-center gap-3 px-3 py-2">
					<entry.icon
						size={18}
						strokeWidth={1.75}
						class={entry.hidden ? 'text-muted' : 'text-primary'}
						aria-hidden="true"
					/>
					<div class="min-w-0 flex-1">
						<p class={['truncate text-sm font-medium', entry.hidden && 'text-muted']}>
							{entry.label}
						</p>
						{#if entry.hidden}
							<p class="text-[12px] text-muted">Masquée · accessible avec Ctrl+K</p>
						{/if}
					</div>
					{#if key}
						<kbd
							class="rounded border border-border bg-surface-muted px-1.5 font-sans text-[11px] font-medium text-muted"
							title="Raccourci clavier"
						>
							Ctrl {key}
						</kbd>
					{/if}
					<div class="flex shrink-0 items-center gap-0.5">
						<Button
							variant="ghost"
							size="sm"
							class="px-2"
							aria-label={entry.hidden
								? `Afficher ${entry.label}`
								: `Masquer ${entry.label}`}
							title={lastVisible
								? 'Au moins une rubrique doit rester affichée'
								: entry.hidden
									? 'Afficher dans la barre latérale'
									: 'Masquer de la barre latérale'}
							disabled={lastVisible}
							onclick={() => toggle(entry)}
						>
							{#if entry.hidden}
								<EyeOff size={15} aria-hidden="true" />
							{:else}
								<Eye size={15} aria-hidden="true" />
							{/if}
						</Button>
						<button
							id={moveId('up', entry.route)}
							type="button"
							aria-label="Monter {entry.label}"
							title="Monter"
							disabled={index === 0}
							onclick={() => void move(entry, -1)}
							class="inline-flex size-8 items-center justify-center rounded-control transition-colors hover:bg-surface-hover disabled:pointer-events-none disabled:opacity-40"
						>
							<ArrowUp size={15} aria-hidden="true" />
						</button>
						<button
							id={moveId('down', entry.route)}
							type="button"
							aria-label="Descendre {entry.label}"
							title="Descendre"
							disabled={index === nav.entries.length - 1}
							onclick={() => void move(entry, 1)}
							class="inline-flex size-8 items-center justify-center rounded-control transition-colors hover:bg-surface-hover disabled:pointer-events-none disabled:opacity-40"
						>
							<ArrowDown size={15} aria-hidden="true" />
						</button>
					</div>
				</li>
			{/each}
			<li class="flex items-center gap-3 px-3 py-2">
				<SETTINGS_NAV.icon
					size={18}
					strokeWidth={1.75}
					class="text-primary"
					aria-hidden="true"
				/>
				<div class="min-w-0 flex-1">
					<p class="text-sm font-medium">{SETTINGS_NAV.label}</p>
					<p class="text-[12px] text-muted">Toujours affiché, en bas de la barre</p>
				</div>
				<kbd
					class="rounded border border-border bg-surface-muted px-1.5 font-sans text-[11px] font-medium text-muted"
					title="Raccourci clavier"
				>
					Ctrl ,
				</kbd>
			</li>
		</ul>

		<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
			<div class="min-w-0">
				<label for="{id}-start" class="text-sm font-medium">Page de démarrage</label>
				<p class="text-[13px] text-muted">
					Ouverte au lancement de Ynov Desktop ; l'Accueil si elle est masquée.
				</p>
			</div>
			<select
				id="{id}-start"
				value={nav.startPage}
				onchange={(event) => setStartPage(event.currentTarget.value as NavRoute)}
				class="h-9 min-w-48 rounded-control border border-border bg-surface px-3 text-sm shadow-card transition-colors outline-none focus-visible:outline-2 focus-visible:outline-offset-0 focus-visible:outline-ring"
			>
				{#each startOptions as option (option.route)}
					<option value={option.route}>{option.label}</option>
				{/each}
			</select>
		</div>
	</div>
</Card>
