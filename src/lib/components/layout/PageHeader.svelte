<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		/** Boutons affichés à droite du titre. */
		actions?: Snippet;
	}

	let { title, description, actions }: Props = $props();
</script>

<svelte:head>
	<title>{title} · Ynov Desktop</title>
</svelte:head>

<!-- Titre de page de la DA : Outfit Semibold 28 px, interlettrage serré ; actions en pilule (kit). -->
<header class="mb-7 flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
	<div class="min-w-0 flex-[1_1_20rem]">
		<h1 class="font-display text-title font-semibold text-balance break-words">
			{title}
		</h1>
		{#if description}
			<p class="mt-1.5 text-[15px] leading-snug text-pretty text-muted">{description}</p>
		{/if}
	</div>
	{#if actions}
		<div class="flex shrink-0 flex-wrap items-center gap-2">{@render actions()}</div>
	{/if}
</header>
