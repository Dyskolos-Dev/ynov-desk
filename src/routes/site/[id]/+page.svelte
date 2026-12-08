<script lang="ts">
	import Globe from '@lucide/svelte/icons/globe';
	import Pencil from '@lucide/svelte/icons/pencil';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PortalView from '#lib/components/portal/PortalView.svelte';
	import SiteDialog from '#lib/components/portal/SiteDialog.svelte';
	import { findSite, presetUrlPatch } from '#lib/components/portal/sites.js';
	import {
		Button,
		Card,
		EmptyState,
		ErrorState,
		Skeleton,
		TextField
	} from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	/**
	 * Site intégré sans page à lui (Messagerie, Teams, OneDrive, Support, sites ajoutés) : le site
	 * tel quel dans la fenêtre, comme l'extranet. Tant qu'un site préréglé n'a pas d'adresse
	 * (Support), la page propose de la coller.
	 */
	const id = $derived(page.params.id ?? '');
	const site = $derived(settings.current ? findSite(id, settings.current) : null);

	let editing = $state(false);

	let urlInput = $state('');
	let urlError = $state<string | null>(null);

	async function saveUrl(event: SubmitEvent) {
		event.preventDefault();
		const preset = site?.preset;
		if (!preset) return;
		const value = urlInput.trim();
		if (!value) {
			urlError = `Collez l'adresse de ${preset.name}.`;
			return;
		}
		urlError = null;
		if (await settings.update((latest) => presetUrlPatch(preset, value, latest))) urlInput = '';
		else urlError = settings.error?.message ?? "L'adresse n'a pas pu être enregistrée.";
	}
</script>

<svelte:head>
	<title>{site?.label ?? 'Site'} · Ynov Desktop</title>
</svelte:head>

{#snippet heading()}
	{#if site}
		<site.icon size={20} strokeWidth={1.75} class="shrink-0 text-primary" aria-hidden="true" />
		<h1 class="truncate font-display text-xl font-semibold tracking-tight">{site.label}</h1>
	{:else}
		<h1 class="truncate font-display text-xl font-semibold tracking-tight">Site</h1>
	{/if}
{/snippet}

{#snippet toolbar()}
	<div class="mb-3 flex min-h-9 items-center gap-3">{@render heading()}</div>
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
		{#if site?.preset}
			{@const preset = site.preset}
			<Card class="mx-auto max-w-2xl">
				<EmptyState
					icon={preset.icon}
					title="Ajoutez l'adresse de {preset.name}"
					description="Collez ici l'adresse de la page (copiez-la depuis la barre d'adresse de votre navigateur). Elle s'affichera dans Ynov Desktop et votre connexion sera gardée."
				>
					{#snippet action()}
						<form class="w-full max-w-md space-y-3 text-left" onsubmit={saveUrl}>
							<TextField
								label="Adresse de {preset.name}"
								type="url"
								inputmode="url"
								spellcheck={false}
								autocomplete="off"
								placeholder={preset.placeholder}
								hint={preset.urlHint}
								error={urlError}
								bind:value={urlInput}
							/>
							<Button type="submit" loading={settings.saving}>
								Afficher le site
							</Button>
						</form>
					{/snippet}
				</EmptyState>
			</Card>
		{:else if settings.current}
			<Card class="mx-auto max-w-2xl">
				<EmptyState
					icon={Globe}
					title="Site introuvable"
					description="Ce site a été supprimé. Les sites se gèrent dans Paramètres → Sites."
				>
					{#snippet action()}
						<a
							href={resolve('/settings')}
							class="inline-flex h-9 items-center rounded-control border border-border bg-surface px-4 text-sm font-medium shadow-card transition-colors hover:bg-surface-hover"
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
				<Skeleton class="mb-4 h-5 w-1/3" />
				<Skeleton lines={3} />
			</Card>
		{/if}
	</div>
{/if}

<SiteDialog open={editing} {site} onclose={() => (editing = false)} />
