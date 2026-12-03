<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import House from '@lucide/svelte/icons/house';
	import Settings from '@lucide/svelte/icons/settings';
	import { getVersion } from '@tauri-apps/api/app';
	import { onMount } from 'svelte';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { session } from '#lib/stores/session.svelte.js';

	type Route = '/' | '/courses' | '/assignments' | '/calendar' | '/grades' | '/settings';

	interface NavItem {
		route: Route;
		label: string;
		icon: LucideIcon;
	}

	const mainItems: NavItem[] = [
		{ route: '/', label: 'Accueil', icon: House },
		{ route: '/courses', label: 'Cours', icon: BookOpen },
		{ route: '/assignments', label: 'Devoirs', icon: ClipboardList },
		{ route: '/calendar', label: 'Calendrier', icon: CalendarDays },
		{ route: '/grades', label: 'Notes & absences', icon: GraduationCap }
	];
	const settingsItem: NavItem = { route: '/settings', label: 'Paramètres', icon: Settings };

	let version = $state<string | null>(null);

	onMount(() => {
		getVersion()
			.then((value) => (version = value))
			.catch((error: unknown) => console.warn('Version indisponible', error));
	});

	function isActive(route: Route): boolean {
		const path = page.url.pathname;
		const href = resolve(route);
		if (route === '/') return path === href;
		return path === href || path.startsWith(`${href}/`);
	}

	const services = $derived([
		{ name: 'Moodle', connected: session.moodleConnected },
		{ name: 'Extranet', connected: session.extranetConnected }
	]);
</script>

{#snippet navLink(item: NavItem)}
	{@const active = isActive(item.route)}
	<a
		href={resolve(item.route)}
		aria-current={active ? 'page' : undefined}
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
	<div class="flex items-center gap-2.5 px-5 pt-5 pb-6">
		<div
			class="flex size-8 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-card"
			aria-hidden="true"
		>
			<span class="font-display text-[15px] font-bold">Y</span>
		</div>
		<span class="font-display text-[15px] font-semibold tracking-tight">Ynov Desk</span>
	</div>

	<nav class="flex flex-1 flex-col gap-1 px-3" aria-label="Navigation principale">
		{#each mainItems as item (item.route)}
			{@render navLink(item)}
		{/each}
		<div class="mt-auto pb-1">
			{@render navLink(settingsItem)}
		</div>
	</nav>

	<footer class="space-y-2 border-t border-border px-5 py-4 text-xs text-muted">
		{#each services as service (service.name)}
			<div class="flex items-center justify-between">
				<span>{service.name}</span>
				<span class="flex items-center gap-1.5">
					<span
						class={[
							'size-1.5 rounded-full',
							service.connected ? 'bg-success' : 'bg-border'
						]}
						aria-hidden="true"
					></span>
					{service.connected ? 'Connecté' : 'Non connecté'}
				</span>
			</div>
		{/each}
		{#if version}
			<p class="pt-1">Version {version}</p>
		{/if}
	</footer>
</aside>
