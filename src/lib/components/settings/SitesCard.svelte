<script lang="ts">
	import Pencil from '@lucide/svelte/icons/pencil';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash from '@lucide/svelte/icons/trash';

	import type { Settings } from '#lib/api/types.js';
	import SiteDialog from '#lib/components/portal/SiteDialog.svelte';
	import {
		MAX_CUSTOM_SITES,
		allSites,
		siteRoute,
		type Site
	} from '#lib/components/portal/sites.js';
	import {
		Badge,
		Button,
		Card,
		Dialog,
		IconChip,
		type ChipColor
	} from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { toast } from '#lib/stores/toast.svelte.js';

	/**
	 * Paramètres → Sites : sites préréglés (adresse modifiable, « Réinitialiser » dans la fenêtre)
	 * et sites ajoutés (ajout, modification, suppression). L'ordre et les rubriques masquées se
	 * règlent dans la carte Barre latérale.
	 */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const sites = $derived(allSites(current));
	const customCount = $derived(current.customSites.length);
	const full = $derived(customCount >= MAX_CUSTOM_SITES);

	/** Fenêtre du site : `undefined` fermée, `null` ajout, sinon le site modifié. */
	let editing = $state.raw<Site | null | undefined>(undefined);
	/** Site dont la suppression est demandée. */
	let deleting = $state.raw<Site | null>(null);

	/** Notes en rose, Extranet en indigo, les outils Microsoft en bleu (voir TOKENS.md) ; un site ajouté prend l'accent. */
	function siteColor(site: Site): ChipColor {
		if (site.custom) return 'accent';
		if (site.route === '/grades') return 'rose';
		if (site.route === '/extranet') return 'indigo';
		return 'blue';
	}

	function isDefault(site: Site): boolean {
		return site.preset !== null && site.url !== null && site.url === site.preset.defaultUrl;
	}

	async function remove(site: Site) {
		const route = siteRoute(site.id);
		const saved = await settings.update((latest) => ({
			customSites: latest.customSites.filter((custom) => custom.id !== site.id),
			sidebarOrder: latest.sidebarOrder.filter((item) => item !== route),
			hiddenNavItems: latest.hiddenNavItems.filter((item) => item !== route)
		}));
		deleting = null;
		if (saved) toast.success(`« ${site.label} » supprimé`);
		else toast.error('Suppression impossible', settings.error);
	}
</script>

<Card
	title="Sites"
	description="Sites affichés dans Ynov Desktop, chacun avec sa rubrique dans la barre latérale. Ils partagent la même connexion Microsoft, gardée d'un lancement à l'autre."
>
	{#snippet actions()}
		<Button
			variant="secondary"
			size="sm"
			disabled={full}
			title={full ? `${MAX_CUSTOM_SITES} sites ajoutés au plus` : undefined}
			onclick={() => (editing = null)}
		>
			<Plus size={14} aria-hidden="true" />
			Ajouter un site
		</Button>
	{/snippet}

	<ul class="divide-y divide-border rounded-control bg-surface-muted px-3.5" aria-label="Sites">
		{#each sites as site (site.id)}
			<li class="flex items-center gap-3 py-2.5">
				<IconChip icon={site.icon} color={siteColor(site)} variant="solid" size="sm" />
				<div class="min-w-0 flex-1">
					<p class="truncate text-sm font-medium">{site.label}</p>
					<p class="truncate text-xs text-muted" title={site.url ?? undefined}>
						{#if site.url}
							{site.url}{#if isDefault(site)}&nbsp;· par défaut{/if}
						{:else}
							Adresse à renseigner
						{/if}
					</p>
				</div>
				{#if site.custom}
					<Badge>Ajouté</Badge>
				{/if}
				<div class="flex shrink-0 items-center gap-0.5">
					<Button
						variant="ghost"
						size="icon"
						aria-label="Modifier {site.label}"
						title={site.custom ? 'Modifier' : "Modifier l'adresse"}
						onclick={() => (editing = site)}
					>
						<Pencil size={15} aria-hidden="true" />
					</Button>
					{#if site.custom}
						<Button
							variant="ghost"
							size="icon"
							aria-label="Supprimer {site.label}"
							title="Supprimer"
							onclick={() => (deleting = site)}
						>
							<Trash size={15} aria-hidden="true" />
						</Button>
					{/if}
				</div>
			</li>
		{/each}
	</ul>
	<p class="mt-3 text-caption text-muted">
		{#if customCount === 0}
			Ajoutez un site avec « Ajouter un site » ou le bouton + de la barre latérale.
		{:else}
			{customCount} site{customCount > 1 ? 's' : ''} ajouté{customCount > 1 ? 's' : ''} sur
			{MAX_CUSTOM_SITES} au plus.
		{/if}
	</p>
</Card>

<SiteDialog
	open={editing !== undefined}
	site={editing ?? null}
	onclose={() => (editing = undefined)}
/>

<Dialog
	open={deleting !== null}
	title="Supprimer « {deleting?.label ?? ''} » ?"
	description="Le site quitte la barre latérale et sa page est fermée. La connexion aux autres sites est gardée."
	onclose={() => (deleting = null)}
>
	<p class="text-sm">Vous pourrez l'ajouter de nouveau à tout moment.</p>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (deleting = null)}>Annuler</Button>
		<Button
			variant="danger"
			loading={settings.saving}
			onclick={() => {
				if (deleting) void remove(deleting);
			}}
		>
			<Trash size={14} aria-hidden="true" />
			Supprimer
		</Button>
	{/snippet}
</Dialog>
