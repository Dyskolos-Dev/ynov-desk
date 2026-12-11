<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	import { IconChip, type ChipColor } from '#lib/components/ui/index.js';

	/**
	 * Ligne de réglage façon Réglages iOS : une petite pastille d'icône colorée à gauche, le
	 * libellé et son explication, et le contrôle à droite (qui passe sous le texte quand la
	 * fenêtre est étroite). Sans `label`, le contenu occupe toute la ligne (ex. un `Switch`, qui
	 * porte déjà son libellé). Les lignes d'une carte se posent dans un `<ul class="divide-y
	 * divide-border">` : le filet les sépare.
	 */
	interface Props {
		icon?: LucideIcon;
		color?: ChipColor;
		label?: string;
		description?: string;
		/** Identifiants du libellé et de l'explication, pour `aria-labelledby` / `aria-describedby`. */
		labelId?: string;
		descriptionId?: string;
		/** Sous-réglage affiché sous la ligne, aligné sur son texte (ex. le délai d'un rappel). */
		sub?: Snippet;
		children?: Snippet;
	}

	let {
		icon,
		color = 'accent',
		label,
		description,
		labelId,
		descriptionId,
		sub,
		children
	}: Props = $props();
</script>

<li class="flex flex-wrap items-center gap-x-3 gap-y-2 py-3 first:pt-0 last:pb-0">
	{#if icon}
		<IconChip {icon} {color} variant="solid" size="sm" />
	{/if}
	{#if label}
		<div class="min-w-0 flex-1 basis-56">
			<p id={labelId} class="text-sm font-medium">{label}</p>
			{#if description}
				<p id={descriptionId} class="text-caption text-muted">{description}</p>
			{/if}
		</div>
		{#if children}
			<div class="flex max-w-full shrink-0 flex-wrap items-center gap-2">
				{@render children()}
			</div>
		{/if}
	{:else if children}
		<div class="min-w-0 flex-1">
			{@render children()}
		</div>
	{/if}
	{#if sub}
		<div
			class="flex w-full flex-wrap items-center justify-between gap-x-6 gap-y-2 rounded-control bg-surface-muted px-3.5 py-2.5"
		>
			{@render sub()}
		</div>
	{/if}
</li>
