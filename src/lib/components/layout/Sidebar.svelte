<script lang="ts">
	import Search from '@lucide/svelte/icons/search';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Spinner } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { updates } from '#lib/stores/updates.svelte.js';

	import { SETTINGS_NAV, type NavItem, type NavRoute } from './nav.js';

	interface Props {
		/** Ouvre la recherche rapide (Ctrl+K). */
		onsearch: () => void;
	}

	let { onsearch }: Props = $props();

	function isActive(route: NavRoute): boolean {
		const path = page.url.pathname;
		const href = resolve(route);
		if (route === '/') return path === href;
		return path === href || path.startsWith(`${href}/`);
	}

	// L'extranet et Hyperplanning n'y figurent pas : on s'y connecte sur le site, dans sa page.
	const services: { service: 'moodle'; name: string }[] = [{ service: 'moodle', name: 'Moodle' }];
</script>

{#snippet navLink(item: NavItem)}
	{@const active = isActive(item.route)}
	<a
		href={resolve(item.route)}
		aria-current={active ? 'page' : undefined}
		aria-keyshortcuts={item.key
			? `Control+${item.key === ',' ? 'Comma' : item.key}`
			: undefined}
		class={[
			'flex items-center gap-3 rounded-control px-3 py-2 text-sm font-medium transition-colors',
			active
				? 'bg-surface text-foreground shadow-card'
				: 'text-muted hover:bg-surface-hover hover:text-foreground'
		]}
	>
		<item.icon
			size={18}
			strokeWidth={active ? 2.25 : 1.75}
			class={active ? 'text-primary' : ''}
			aria-hidden="true"
		/>
		{item.label}
	</a>
{/snippet}

<aside class="flex w-60 shrink-0 flex-col border-r border-border bg-sidebar">
	<div class="flex items-center gap-2.5 px-5 pt-5 pb-4">
		<div
			class="flex size-8 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-card"
			aria-hidden="true"
		>
			<span class="font-display text-[15px] font-bold">Y</span>
		</div>
		<span class="font-display text-[15px] font-semibold tracking-tight">Ynov Desk</span>
	</div>

	<div class="px-3 pb-4">
		<button
			type="button"
			onclick={onsearch}
			aria-keyshortcuts="Control+K"
			class="flex h-9 w-full items-center gap-2.5 rounded-control border border-border bg-surface px-3 text-[13px] text-muted shadow-card transition-colors hover:text-foreground"
		>
			<Search size={15} aria-hidden="true" />
			<span class="flex-1 text-left">Rechercher…</span>
			<kbd
				class="rounded border border-border bg-surface-muted px-1.5 font-sans text-[11px] font-medium"
			>
				Ctrl K
			</kbd>
		</button>
	</div>

	<nav class="flex flex-1 flex-col gap-1 px-3" aria-label="Navigation principale">
		{#each settings.sidebar.visible as item (item.route)}
			{@render navLink(item)}
		{/each}
		<div class="mt-auto pb-1">
			{@render navLink(SETTINGS_NAV)}
		</div>
	</nav>

	<footer
		class="space-y-1 border-t border-border px-3 py-3 text-xs"
		aria-label="État des comptes"
	>
		{#each services as item (item.service)}
			{@const connected = session.isConnected(item.service)}
			{@const pending = session.pending === item.service}
			<div class="flex h-8 items-center justify-between gap-2 px-2">
				<span class="font-medium text-muted">{item.name}</span>
				{#if !session.ready || pending}
					<Spinner size="sm" class="text-muted" label="Connexion en cours" />
				{:else if connected}
					<a
						href={resolve('/settings')}
						class="flex items-center gap-1.5 rounded-full bg-success-soft px-2 py-0.5 font-medium text-success-soft-foreground"
						title="Gérer le compte {item.name}"
					>
						<span class="size-1.5 rounded-full bg-success" aria-hidden="true"></span>
						Connecté
					</a>
				{:else}
					<button
						type="button"
						disabled={session.busy}
						onclick={() => void session.login(item.service)}
						class="flex items-center gap-1.5 rounded-full bg-surface-muted px-2 py-0.5 font-medium text-muted transition-colors hover:bg-primary-soft hover:text-primary-soft-foreground disabled:opacity-60"
						title="Se connecter à {item.name}"
					>
						<span class="size-1.5 rounded-full bg-muted" aria-hidden="true"></span>
						Se connecter
					</button>
				{/if}
			</div>
		{/each}
		{#if updates.currentVersion}
			<p class="px-2 pt-1 text-muted">Version {updates.currentVersion}</p>
		{/if}
	</footer>
</aside>
