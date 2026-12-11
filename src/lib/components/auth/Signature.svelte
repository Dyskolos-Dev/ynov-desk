<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	import LogoMark from './LogoMark.svelte';

	/**
	 * Signature de la DA (branding/da-v2/03-signature.html) : le logo, « Ynov Desktop » en Outfit
	 * avec « Desktop » au dégradé du logo, et la devise.
	 *
	 * - `stacked` : logo au-dessus, texte centré (écran de bienvenue, assistant) ;
	 * - `inline` : petit logo et nom sur une ligne (en-tête de l'assistant).
	 */
	interface Props {
		layout?: 'stacked' | 'inline';
		/** Affiche la devise « Tout ton campus. Une seule app. » sous le nom. */
		tagline?: boolean;
		/** Halo coloré doux sous le logo (élément mis en avant de l'écran). */
		halo?: boolean;
		/** Élément du nom : `h1` quand la signature est le titre de l'écran. */
		as?: 'p' | 'h1' | 'h2';
		class?: ClassValue;
	}

	let {
		layout = 'stacked',
		tagline = false,
		halo = false,
		as = 'p',
		class: className
	}: Props = $props();
</script>

{#if layout === 'inline'}
	<span class={['inline-flex items-center gap-2.5', className]}>
		<LogoMark {halo} class="size-8" />
		<span class="font-display text-[17px] font-semibold tracking-tight">
			Ynov <span class="text-gradient-brand">Desktop</span>
		</span>
	</span>
{:else}
	<div class={['flex flex-col items-center text-center', className]}>
		<LogoMark {halo} class="size-24" />
		<svelte:element
			this={as}
			class="mt-5 font-display text-[2.75rem] leading-none font-semibold tracking-[-0.035em]"
		>
			Ynov <span class="text-gradient-brand">Desktop</span>
		</svelte:element>
		{#if tagline}
			<p class="mt-3 font-display text-xl font-medium tracking-[-0.01em]">
				Tout ton campus. Une seule app.
			</p>
		{/if}
	</div>
{/if}
