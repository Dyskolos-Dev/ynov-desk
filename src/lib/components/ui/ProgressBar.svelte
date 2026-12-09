<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		/** Pourcentage de 0 à 100 ; `null` = progression indéterminée. */
		value: number | null;
		label: string;
		class?: ClassValue;
	}

	let { value, label, class: className }: Props = $props();

	const clamped = $derived(value === null ? null : Math.max(0, Math.min(100, value)));
</script>

<div
	role="progressbar"
	aria-label={label}
	aria-valuemin={0}
	aria-valuemax={100}
	aria-valuenow={clamped ?? undefined}
	class={['h-1.5 overflow-hidden rounded-full bg-border', className]}
>
	{#if clamped === null}
		<div class="indeterminate h-full w-1/3 rounded-full bg-primary"></div>
	{:else}
		<div
			class="h-full rounded-full bg-primary transition-[width] duration-300 ease-out"
			style:width="{clamped}%"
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
