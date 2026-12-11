<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';
	import Search from '@lucide/svelte/icons/search';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import markDark from '#lib/assets/logo/mark-dark.svg';
	import markLight from '#lib/assets/logo/mark-light.svg';
	import MadeBy from '#lib/components/layout/MadeBy.svelte';
	import SiteDialog from '#lib/components/portal/SiteDialog.svelte';
	import { MAX_CUSTOM_SITES, siteRoute } from '#lib/components/portal/sites.js';
	import { IconChip, Spinner } from '#lib/components/ui/index.js';
	import { portal } from '#lib/stores/portal.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { updates } from '#lib/stores/updates.svelte.js';

	import {
		SETTINGS_NAV,
		navHref,
		routeSite,
		unreadBadge,
		unreadLabel,
		type NavItem,
		type NavRoute
	} from './nav.js';

	interface Props {
		/** Ouvre la recherche rapide (Ctrl+K). */
		onsearch: () => void;
	}

	let { onsearch }: Props = $props();

	function isActive(route: NavRoute): boolean {
		const path = page.url.pathname;
		const href = navHref(route);
		if (route === '/') return path === href;
		return path === href || path.startsWith(`${href}/`);
	}

	// L'extranet et Hyperplanning n'y figurent pas : on s'y connecte sur le site, dans sa page.
	const services: { service: 'moodle'; name: string }[] = [{ service: 'moodle', name: 'Moodle' }];

	/** Fenêtre « Ajouter un site » (bouton « + »). */
	let adding = $state(false);
	const canAdd = $derived(
		settings.current !== null && settings.current.customSites.length < MAX_CUSTOM_SITES
	);

	function opened(id: string) {
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- navHref() appelle resolve()
		void goto(navHref(siteRoute(id)));
	}

	/** Messages non lus du site de la rubrique (Messagerie, Teams), lus même site masqué. */
	function unreadOf(route: NavRoute): number {
		const site = routeSite(route);
		return site === null ? 0 : portal.unreadCount(site);
	}
</script>

{#snippet navLink(item: NavItem)}
	{@const active = isActive(item.route)}
	{@const unread = unreadOf(item.route)}
	{@const badge = unreadBadge(unread)}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- navHref() appelle resolve() -->
	<a
		href={navHref(item.route)}
		aria-current={active ? 'page' : undefined}
		aria-keyshortcuts={item.key
			? `Control+${item.key === ',' ? 'Comma' : item.key}`
			: undefined}
		class={[
			'flex shrink-0 items-center gap-3 rounded-control px-3 py-2.5 text-[15px] leading-6 text-foreground transition-[background-color,box-shadow] duration-150',
			active ? 'bg-surface font-semibold shadow-card' : 'font-medium hover:bg-surface-hover'
		]}
	>
		<IconChip icon={item.icon} color={item.color} variant="solid" size="sm" />
		<span class="min-w-0 flex-1 truncate">{item.label}</span>
		{#if badge}
			<span
				class="h-5 min-w-5 shrink-0 rounded-pill bg-danger px-1.5 text-center text-label leading-5 font-semibold text-danger-foreground tabular-nums"
				title={unreadLabel(unread)}
				aria-hidden="true"
			>
				{badge}
			</span>
			<span class="sr-only">, {unreadLabel(unread)}</span>
		{/if}
	</a>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
{/snippet}

<aside class="flex w-64 shrink-0 flex-col border-r border-border bg-sidebar">
	<div class="flex items-center gap-3 px-5 pt-5 pb-4">
		<!-- Logo de l'app : variante claire ou sombre selon le thème. -->
		<img
			src={markLight}
			alt=""
			class="size-9 shrink-0 dark:hidden"
			width="36"
			height="36"
			draggable="false"
		/>
		<img
			src={markDark}
			alt=""
			class="hidden size-9 shrink-0 dark:block"
			width="36"
			height="36"
			draggable="false"
		/>
		<span class="truncate font-display text-[17px] font-semibold tracking-tight">
			Ynov Desktop
		</span>
	</div>

	<div class="px-3.5 pb-4">
		<button
			type="button"
			onclick={onsearch}
			aria-keyshortcuts="Control+K"
			class="flex h-9 w-full items-center gap-2.5 rounded-control bg-surface px-3 text-caption text-muted shadow-card transition-colors hover:text-foreground"
		>
			<Search size={15} aria-hidden="true" />
			<span class="flex-1 text-left">Rechercher…</span>
			<kbd
				class="rounded-md bg-surface-hover px-1.5 font-sans text-label leading-5 font-medium"
			>
				Ctrl K
			</kbd>
		</button>
	</div>

	<nav
		class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto px-3.5"
		aria-label="Navigation principale"
	>
		{#each settings.sidebar.visible as item (item.route)}
			{@render navLink(item)}
		{/each}
		<button
			type="button"
			disabled={!canAdd}
			onclick={() => (adding = true)}
			title={canAdd
				? 'Afficher un autre site dans Ynov Desktop'
				: `${MAX_CUSTOM_SITES} sites ajoutés au plus`}
			class="group flex shrink-0 items-center gap-3 rounded-control px-3 py-2.5 text-sm font-medium text-muted transition-colors hover:bg-surface-hover hover:text-foreground disabled:pointer-events-none disabled:opacity-50"
		>
			<span
				class="inline-flex size-6 shrink-0 items-center justify-center rounded-chip border border-dashed border-border-strong transition-colors group-hover:border-solid group-hover:bg-surface"
				aria-hidden="true"
			>
				<Plus size={14} strokeWidth={2.25} />
			</span>
			Ajouter un site
		</button>
		<div class="mt-auto pb-1">
			{@render navLink(SETTINGS_NAV)}
		</div>
	</nav>

	<footer
		class="space-y-1 border-t border-border px-3.5 py-3 text-xs"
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
						class="flex items-center gap-1.5 rounded-pill bg-success-soft px-2.5 py-0.5 font-medium text-success-soft-foreground"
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
						class="flex items-center gap-1.5 rounded-pill bg-surface-hover px-2.5 py-0.5 font-medium text-muted transition-colors hover:bg-primary-soft hover:text-primary-soft-foreground disabled:opacity-60"
						title="Se connecter à {item.name}"
					>
						<span class="size-1.5 rounded-full bg-muted" aria-hidden="true"></span>
						Se connecter
					</button>
				{/if}
			</div>
		{/each}
		<p class="flex flex-wrap items-center gap-x-1.5 px-2 pt-1 text-muted">
			{#if updates.currentVersion}
				<span>Version {updates.currentVersion}</span>
				<span aria-hidden="true">·</span>
			{/if}
			<MadeBy />
		</p>
	</footer>
</aside>

<SiteDialog open={adding} onclose={() => (adding = false)} onsaved={opened} />
