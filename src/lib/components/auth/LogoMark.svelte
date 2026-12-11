<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	import markDark from '#lib/assets/logo/mark-dark.svg';
	import markLight from '#lib/assets/logo/mark-light.svg';

	/**
	 * Logo de l'app (tuile et « Y »), dans la version du thème : tuile claire en clair, sombre en
	 * sombre. Décoratif : le texte voisin nomme l'application. La taille vient de `class`
	 * (`size-24`…).
	 */
	interface Props {
		/** Halo coloré doux sous la tuile (élément mis en avant de l'écran). */
		halo?: boolean;
		class?: ClassValue;
	}

	let { halo = false, class: className }: Props = $props();
</script>

<span class={['relative inline-block shrink-0', className]} aria-hidden="true">
	{#if halo}
		<span class="halo absolute inset-[10%] rounded-[22%]"></span>
	{/if}
	<img src={markLight} alt="" class="relative size-full dark:hidden" draggable="false" />
	<img src={markDark} alt="" class="relative hidden size-full dark:block" draggable="false" />
</span>

<style>
	/* Halo de la DA sous la tuile : bleu, indigo et violet du dégradé, très flou. */
	.halo {
		background: linear-gradient(
			90deg,
			var(--color-brand-blue),
			var(--color-brand-indigo),
			var(--color-brand-violet)
		);
		filter: blur(20px);
		opacity: 0.4;
		transform: translateY(16%);
	}

	:global(.dark) .halo {
		opacity: 0.55;
	}
</style>
