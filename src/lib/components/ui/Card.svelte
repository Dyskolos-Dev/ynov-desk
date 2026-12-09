<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	interface Props extends HTMLAttributes<HTMLElement> {
		title?: string;
		description?: string;
		/** Icône Lucide affichée dans une pastille avant le titre, ex. `icon={BookOpen}`. */
		icon?: LucideIcon;
		/** Boutons affichés à droite du titre. */
		actions?: Snippet;
		children?: Snippet;
		/** Marge intérieure autour du contenu (désactiver pour une liste ou un tableau bord à bord). */
		padded?: boolean;
		/** La carte entière est cliquable : elle se soulève au survol. */
		interactive?: boolean;
	}

	let {
		title,
		description,
		icon: Icon,
		actions,
		children,
		padded = true,
		interactive = false,
		class: className,
		...rest
	}: Props = $props();

	const hasHeader = $derived(Boolean(title || description || actions));
</script>

<section
	class={[
		'rounded-card border border-border bg-surface shadow-card',
		interactive && 'card-interactive',
		className
	]}
	{...rest}
>
	{#if hasHeader}
		<header class="flex items-start justify-between gap-4 px-5 pt-4">
			<div class="flex min-w-0 items-start gap-3">
				{#if Icon}
					<div
						class="flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary-soft text-primary-soft-foreground"
						aria-hidden="true"
					>
						<Icon size={16} />
					</div>
				{/if}
				<div class={['min-w-0', Icon && !description && 'flex min-h-8 items-center']}>
					{#if title}
						<h2 class="text-heading font-semibold">{title}</h2>
					{/if}
					{#if description}
						<p class="mt-0.5 text-caption text-muted">{description}</p>
					{/if}
				</div>
			</div>
			{#if actions}
				<div class="flex shrink-0 items-center gap-2">{@render actions()}</div>
			{/if}
		</header>
	{/if}
	{#if children}
		<!-- Sans marge : contenu bord à bord, juste séparé du titre s'il y en a un. -->
		<div class={[padded ? 'p-5' : hasHeader && 'pt-3']}>{@render children()}</div>
	{/if}
</section>
