<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	interface Props extends HTMLAttributes<HTMLElement> {
		title?: string;
		description?: string;
		/** Boutons affichés à droite du titre. */
		actions?: Snippet;
		children?: Snippet;
		/** Marge intérieure autour du contenu (désactiver pour une liste ou un tableau bord à bord). */
		padded?: boolean;
	}

	let {
		title,
		description,
		actions,
		children,
		padded = true,
		class: className,
		...rest
	}: Props = $props();
</script>

<section class={['rounded-card border border-border bg-surface shadow-card', className]} {...rest}>
	{#if title || description || actions}
		<header class="flex items-start justify-between gap-4 px-5 pt-4">
			<div class="min-w-0">
				{#if title}
					<h2 class="text-[15px] font-semibold">{title}</h2>
				{/if}
				{#if description}
					<p class="mt-0.5 text-[13px] text-muted">{description}</p>
				{/if}
			</div>
			{#if actions}
				<div class="flex shrink-0 items-center gap-2">{@render actions()}</div>
			{/if}
		</header>
	{/if}
	{#if children}
		<div class={padded ? 'p-5' : 'pt-3'}>{@render children()}</div>
	{/if}
</section>
