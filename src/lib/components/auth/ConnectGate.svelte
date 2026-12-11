<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import { session, type LoginService } from '#lib/stores/session.svelte.js';

	import LogoMark from './LogoMark.svelte';
	import ServiceConnect from './ServiceConnect.svelte';

	/**
	 * Affiche `children` si le service est connecté ; sinon une invitation à se connecter, à la
	 * DA : le logo, un titre en Outfit et le bouton en pilule. Pendant la lecture initiale de
	 * l'état de connexion, affiche `loading`.
	 */
	interface Props {
		service: LoginService;
		/** Ce que la connexion permet de voir, ex. « Vos cours apparaîtront ici. » */
		description: string;
		children: Snippet;
		loading?: Snippet;
		/** Dans une carte : plus petit, bouton `sm`. Sinon : invitation de pleine page. */
		compact?: boolean;
		class?: ClassValue;
	}

	let {
		service,
		description,
		children,
		loading,
		compact = false,
		class: className
	}: Props = $props();

	const title = 'Connectez-vous à Moodle';
</script>

{#if !session.ready}
	{@render loading?.()}
{:else if session.isConnected(service)}
	{@render children()}
{:else}
	<div
		class={[
			'flex flex-col items-center justify-center text-center',
			compact ? 'px-4 py-6' : 'px-6 py-14',
			className
		]}
	>
		<LogoMark halo={!compact} class={compact ? 'mb-4 size-12' : 'mb-6 size-20'} />
		<h3
			class={[
				'font-display font-semibold tracking-tight',
				compact ? 'text-lg' : 'text-[1.625rem] leading-tight'
			]}
		>
			{title}
		</h3>
		<p class={['mt-1.5 max-w-md text-pretty text-muted', compact ? 'text-sm' : 'text-[15px]']}>
			{description}
		</p>
		<div class={compact ? 'mt-4' : 'mt-6'}>
			<ServiceConnect {service} size={compact ? 'sm' : 'lg'} />
		</div>
	</div>
{/if}
