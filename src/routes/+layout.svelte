<script lang="ts">
	import '../app.css';

	import { onMount } from 'svelte';

	import { asset } from '$app/paths';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	onMount(() => {
		void settings.load();
		void session.refresh();
	});
</script>

<svelte:head>
	<link rel="icon" type="image/png" href={asset('favicon.png')} />
</svelte:head>

<div class="flex h-screen overflow-hidden">
	<Sidebar />
	<main class="min-w-0 flex-1 overflow-y-auto">
		<div class="mx-auto max-w-5xl px-8 py-8">
			{@render children()}
		</div>
	</main>
</div>
