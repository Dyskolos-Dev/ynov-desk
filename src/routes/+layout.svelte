<script lang="ts">
	import '../app.css';

	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { goto } from '$app/navigation';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import CommandPalette from '#lib/components/layout/CommandPalette.svelte';
	import { ALL_NAV } from '#lib/components/layout/nav.js';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import UpdateBanner from '#lib/components/layout/UpdateBanner.svelte';
	import { Toaster } from '#lib/components/ui/index.js';
	import { resetService } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { sync } from '#lib/stores/sync.svelte.js';
	import { updates } from '#lib/stores/updates.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	let paletteOpen = $state(false);

	onMount(() => {
		void settings.load();
		void session.refresh();
		const stops = [session.watch(), updates.start(), sync.start()];
		return () => {
			for (const stop of stops) stop();
		};
	});

	// Après une déconnexion (ou une session expirée), les données du service sont oubliées.
	let wasConnected = { moodle: false, extranet: false };
	$effect(() => {
		const now = { moodle: session.moodleConnected, extranet: session.extranetConnected };
		if (wasConnected.moodle && !now.moodle) resetService('moodle');
		if (wasConnected.extranet && !now.extranet) resetService('extranet');
		wasConnected = now;
	});

	/** Raccourcis globaux : Ctrl+K recherche, Ctrl+1…5 pages, Ctrl+, paramètres. */
	function onkeydown(event: KeyboardEvent) {
		if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
		const key = event.key.toLowerCase();
		if (key === 'k') {
			event.preventDefault();
			paletteOpen = !paletteOpen;
			return;
		}
		const item = ALL_NAV.find((entry) => entry.key === key);
		if (item) {
			event.preventDefault();
			paletteOpen = false;
			void goto(resolve(item.route));
		}
	}
</script>

<svelte:head>
	<link rel="icon" type="image/png" href={asset('favicon.png')} />
</svelte:head>

<svelte:window {onkeydown} />

<a
	href="#contenu"
	class="sr-only z-50 rounded-control bg-surface px-3 py-2 shadow-raised focus:not-sr-only focus:fixed focus:top-3 focus:left-3"
>
	Aller au contenu
</a>

<div class="flex h-screen overflow-hidden">
	<Sidebar onsearch={() => (paletteOpen = true)} />
	<div class="flex min-w-0 flex-1 flex-col">
		<UpdateBanner />
		<main id="contenu" tabindex="-1" class="min-w-0 flex-1 overflow-y-auto outline-none">
			{#key page.url.pathname}
				<div class="mx-auto max-w-6xl px-8 py-8" in:fade={{ duration: motion(120) }}>
					{@render children()}
				</div>
			{/key}
		</main>
	</div>
</div>

<CommandPalette open={paletteOpen} onclose={() => (paletteOpen = false)} />
<Toaster />
