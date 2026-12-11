<script lang="ts">
	import Globe from '@lucide/svelte/icons/globe';
	import Pencil from '@lucide/svelte/icons/pencil';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PortalView from '#lib/components/portal/PortalView.svelte';
	import SiteDialog from '#lib/components/portal/SiteDialog.svelte';
	import { findSite, siteColor } from '#lib/components/portal/sites.js';
	import {
		Button,
		Card,
		EmptyState,
		ErrorState,
		IconChip,
		Skeleton
	} from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	/**
	 * Site intégré sans page à lui (Messagerie, Teams, OneDrive, sites ajoutés) : le site tel quel
	 * dans la fenêtre, comme l'extranet. Un site qui n'existe pas (supprimé, ou Support, retiré
	 * après la 1.0.0) affiche « Site introuvable ».
	 */
	const id = $derived(page.params.id ?? '');
	const site = $derived(settings.current ? findSite(id, settings.current) : null);

	let editing = $state(false);
</script>

<svelte:head>
	<title>{site?.label ?? 'Site'} · Ynov Desktop</title>
</svelte:head>

{#snippet heading()}
	{#if site}
		<IconChip icon={site.icon} color={siteColor(site.id)} variant="solid" />
		<h1 class="truncate font-display text-title font-semibold">{site.label}</h1>
	{:else}
		<h1 class="truncate font-display text-title font-semibold">Site</h1>
	{/if}
{/snippet}

{#snippet toolbar()}
	<div class="mb-4 flex min-h-10 items-center gap-3">{@render heading()}</div>
{/snippet}

{#if site?.url}
	{#key site.id}
		<PortalView site={site.id} name={site.name} header={heading}>
			{#snippet actions()}
				<Button
					variant="ghost"
					size="sm"
					title={site.custom ? 'Modifier le site' : "Modifier l'adresse"}
					aria-label={site.custom ? 'Modifier le site' : "Modifier l'adresse"}
					onclick={() => (editing = true)}
				>
					<Pencil size={15} aria-hidden="true" />
					<span class="hidden lg:inline">Modifier</span>
				</Button>
			{/snippet}
		</PortalView>
	{/key}
{:else}
	{@render toolbar()}
	<div class="min-h-0 flex-1 overflow-y-auto">
		{#if settings.current}
			<Card class="mx-auto max-w-2xl">
				<EmptyState
					icon={Globe}
					title="Site introuvable"
					description="Ce site a été supprimé. Les sites se gèrent dans Paramètres → Sites."
				>
					{#snippet action()}
						<a
							href={resolve('/settings')}
							class="inline-flex h-9 items-center rounded-pill border border-border-strong bg-surface px-4.5 text-sm font-medium shadow-xs transition-colors hover:bg-surface-hover"
						>
							Ouvrir les paramètres
						</a>
					{/snippet}
				</EmptyState>
			</Card>
		{:else if settings.error}
			<Card class="mx-auto max-w-2xl">
				<ErrorState
					error={settings.error}
					retrying={settings.loading}
					onretry={() => void settings.load()}
				/>
			</Card>
		{:else}
			<Card class="mx-auto max-w-2xl">
				<Skeleton class="mb-4 h-5 w-1/3 rounded-pill" />
				<Skeleton lines={3} />
			</Card>
		{/if}
	</div>
{/if}

<SiteDialog open={editing} {site} onclose={() => (editing = false)} />
