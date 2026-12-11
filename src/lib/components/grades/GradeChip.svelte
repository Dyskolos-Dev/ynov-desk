<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	/**
	 * Note en puce de la DA : pilule au fond doux de sa couleur (vert à partir de 12, orange de
	 * 10 à 12, rose en dessous, neutre pour une mention), chiffres tabulaires.
	 */
	interface Props {
		tone: 'success' | 'warning' | 'danger' | 'neutral';
		/** `lg` : moyenne mise en avant. */
		size?: 'md' | 'lg';
		children: Snippet;
		class?: ClassValue;
	}

	let { tone, size = 'md', children, class: className }: Props = $props();

	const tones = {
		success: 'bg-success-soft text-success-soft-foreground',
		warning: 'bg-warning-soft text-warning-soft-foreground',
		danger: 'bg-danger-soft text-danger-soft-foreground',
		neutral: 'bg-surface-hover text-foreground/70'
	} as const;
</script>

<span
	class={[
		'inline-flex items-baseline gap-1 rounded-pill font-semibold whitespace-nowrap tabular-nums',
		size === 'lg' ? 'px-3.5 py-1 font-display text-lg tracking-tight' : 'px-2.5 py-0.5 text-sm',
		tones[tone],
		className
	]}
>
	{@render children()}
</span>
