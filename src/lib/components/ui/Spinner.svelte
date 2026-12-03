<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		size?: 'sm' | 'md' | 'lg';
		/** Texte lu par les lecteurs d'écran. */
		label?: string;
		class?: ClassValue;
	}

	let { size = 'md', label = 'Chargement…', class: className }: Props = $props();

	const sizes = { sm: 'size-4', md: 'size-5', lg: 'size-8' } as const;
</script>

<span role="status" class={['inline-flex shrink-0', className]}>
	<svg class={['animate-spin', sizes[size]]} viewBox="0 0 24 24" fill="none" aria-hidden="true">
		<circle
			cx="12"
			cy="12"
			r="9.5"
			stroke="currentColor"
			stroke-opacity="0.2"
			stroke-width="3"
		/>
		<path
			d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5"
			stroke="currentColor"
			stroke-width="3"
			stroke-linecap="round"
		/>
	</svg>
	<span class="sr-only">{label}</span>
</span>
