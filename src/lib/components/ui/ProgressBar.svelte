<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		/** Pourcentage de 0 à 100 ; `null` = progression indéterminée. */
		value: number | null;
		label: string;
		/**
		 * Remplissage au dégradé du logo (barre d'accent mise en avant) au lieu de la couleur
		 * d'accent. La barre dévoile le dégradé de gauche à droite à mesure qu'elle avance.
		 */
		gradient?: boolean;
		class?: ClassValue;
	}

	let { value, label, gradient = false, class: className }: Props = $props();

	const clamped = $derived(value === null ? null : Math.max(0, Math.min(100, value)));
	// Dégradé à l'échelle de la piste entière, pas du seul remplissage.
	const gradientSize = $derived(
		gradient && clamped ? `${(100 * 100) / clamped}% 100%` : undefined
	);
</script>

<div
	role="progressbar"
	aria-label={label}
	aria-valuemin={0}
	aria-valuemax={100}
	aria-valuenow={clamped ?? undefined}
	class={['h-1.5 overflow-hidden rounded-pill bg-surface-hover', className]}
>
	{#if clamped === null}
		<div
			class={[
				'indeterminate h-full w-1/3 rounded-pill',
				gradient ? 'bg-gradient-brand' : 'bg-accent'
			]}
		></div>
	{:else}
		<div
			class={[
				'h-full rounded-pill transition-[width] duration-300 ease-out',
				gradient ? 'bg-gradient-brand' : 'bg-accent'
			]}
			style:width="{clamped}%"
			style:background-size={gradientSize}
		></div>
	{/if}
</div>

<style>
	.indeterminate {
		animation: slide 1.2s ease-in-out infinite;
	}

	@keyframes slide {
		from {
			transform: translateX(-100%);
		}
		to {
			transform: translateX(300%);
		}
	}
</style>
