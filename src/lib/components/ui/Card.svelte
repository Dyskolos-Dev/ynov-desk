<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	import type { ChipColor } from './chip.js';
	import IconChip from './IconChip.svelte';

	/**
	 * Carte de la DA : fond de carte, coins de 18 px, ombre douce et pas de bordure. Les cartes
	 * se posent sur le fond de la fenêtre (`bg-background`), jamais les unes dans les autres.
	 */
	interface Props extends HTMLAttributes<HTMLElement> {
		title?: string;
		description?: string;
		/** Icône Lucide affichée dans une pastille avant le titre, ex. `icon={BookOpen}`. */
		icon?: LucideIcon;
		/** Couleur de la pastille de l'icône : l'accent, ou la couleur DA de la rubrique. */
		iconColor?: ChipColor;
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
		icon,
		iconColor = 'accent',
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
	class={['rounded-card bg-surface shadow-card', interactive && 'card-interactive', className]}
	{...rest}
>
	{#if hasHeader}
		<header class="flex items-start justify-between gap-4 px-5 pt-5">
			<div class="flex min-w-0 items-start gap-3">
				{#if icon}
					<IconChip {icon} color={iconColor} />
				{/if}
				<div class={['min-w-0', icon && !description && 'flex min-h-8 items-center']}>
					{#if title}
						<h2 class="font-display text-heading font-semibold">{title}</h2>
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
		<div class={[padded ? (hasHeader ? 'px-5 pt-4 pb-5' : 'p-5') : hasHeader && 'pt-3']}>
			{@render children()}
		</div>
	{/if}
</section>
