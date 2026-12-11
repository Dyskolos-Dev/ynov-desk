<script lang="ts">
	import '../app.css';

	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { goto } from '$app/navigation';
	import { asset } from '$app/paths';
	import { page } from '$app/state';
	import CommandPalette from '#lib/components/layout/CommandPalette.svelte';
	import { SETTINGS_NAV, isPortalPath, navHref } from '#lib/components/layout/nav.js';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import UpdateBanner from '#lib/components/layout/UpdateBanner.svelte';
	import Onboarding from '#lib/components/onboarding/Onboarding.svelte';
	import { onboarding } from '#lib/components/onboarding/onboarding.svelte.js';
	import { Toaster } from '#lib/components/ui/index.js';
	import { resetService } from '#lib/stores/data.svelte.js';
	import { portal } from '#lib/stores/portal.svelte.js';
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
		const stops = [session.watch(), updates.start(), sync.start(), portal.start()];
		return () => {
			for (const stop of stops) stop();
		};
	});

	// Après une déconnexion (ou une session expirée), les données Moodle sont oubliées.
	let wasConnected = false;
	$effect(() => {
		const now = session.moodleConnected;
		if (wasConnected && !now) resetService('moodle');
		wasConnected = now;
	});

	/** Page d'un site intégré : toute la zone de contenu, sans défilement. */
	const portalPage = $derived(isPortalPath(page.url.pathname));

	/**
	 * Raccourcis globaux : Ctrl+K recherche, Ctrl+1…N rubriques visibles de la barre latérale
	 * (dans son ordre), Ctrl+, paramètres. Quand le focus est dans un site intégré, le clavier va
	 * au site (webview séparée) : un clic dans Ynov Desktop (barre latérale, barre d'outils) les rend
	 * de nouveau disponibles.
	 */
	function onkeydown(event: KeyboardEvent) {
		if (onboarding.visible) return;
		if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
		const key = event.key.toLowerCase();
		if (key === 'k') {
			event.preventDefault();
			paletteOpen = !paletteOpen;
			return;
		}
		const item = [...settings.sidebar.visible, SETTINGS_NAV].find((entry) => entry.key === key);
		if (item) {
			event.preventDefault();
			paletteOpen = false;
			// eslint-disable-next-line svelte/no-navigation-without-resolve -- navHref() appelle resolve()
			void goto(navHref(item.route));
		}
	}
</script>

<svelte:head>
	<link rel="icon" type="image/png" href={asset('favicon.png')} />
</svelte:head>

<svelte:window {onkeydown} />

<a
	href="#contenu"
	class="sr-only z-50 rounded-pill bg-surface px-4 py-2 text-sm font-medium shadow-overlay focus:not-sr-only focus:fixed focus:top-3 focus:left-3"
>
	Aller au contenu
</a>

<!--
	Assistant de configuration : au premier lancement (ou relancé depuis Paramètres), il remplace
	l'application. Tant que les réglages ne sont pas lus et qu'on ne sait pas encore s'il le faut,
	rien n'est affiché (pas d'éclair de l'interface juste avant l'assistant).
-->
{#if onboarding.visible}
	<Onboarding />
{:else if !onboarding.deciding}
	<!-- Cadre de la DA : fond de fenêtre (#F5F5F7 / #000), cartes posées dessus. -->
	<div class="flex h-screen overflow-hidden bg-background text-foreground">
		<Sidebar onsearch={() => (paletteOpen = true)} />
		<div class="flex min-w-0 flex-1 flex-col">
			<UpdateBanner wide={portalPage} />
			<main
				id="contenu"
				tabindex="-1"
				class={[
					'min-w-0 flex-1 outline-none',
					portalPage ? 'overflow-hidden' : 'overflow-y-auto'
				]}
			>
				{#key page.url.pathname}
					<div
						class={portalPage
							? 'flex h-full min-h-0 flex-col px-6 pt-5 pb-6'
							: 'mx-auto max-w-6xl px-8 pt-7 pb-10'}
						in:fade={{ duration: motion(120) }}
					>
						{@render children()}
					</div>
				{/key}
			</main>
		</div>
	</div>

	<CommandPalette open={paletteOpen} onclose={() => (paletteOpen = false)} />
{/if}
<Toaster />
