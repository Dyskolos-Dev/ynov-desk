<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		/** Nombre de lignes de texte simulées (la dernière est plus courte). */
		lines?: number;
		/** Classes de taille et de forme, ex. `h-24 w-full` ou `size-10 rounded-full`. */
		class?: ClassValue;
	}

	let { lines = 1, class: className = 'h-4 w-full' }: Props = $props();
</script>

{#if lines > 1}
	<div class="space-y-2" aria-hidden="true">
		{#each { length: lines }, index (index)}
			<div
				class={[
					'h-3.5 animate-pulse rounded-md bg-surface-muted',
					index === lines - 1 ? 'w-2/3' : 'w-full'
				]}
			></div>
		{/each}
	</div>
{:else}
	<div class={['animate-pulse rounded-md bg-surface-muted', className]} aria-hidden="true"></div>
{/if}
