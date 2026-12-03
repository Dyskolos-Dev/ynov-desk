<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import { EmptyState } from '#lib/components/ui/index.js';
	import { session, type LoginService } from '#lib/stores/session.svelte.js';

	import ServiceConnect from './ServiceConnect.svelte';

	/**
	 * Affiche `children` si le service est connecté ; sinon une invitation à se connecter.
	 * Pendant la lecture initiale de l'état de connexion, affiche `loading`.
	 */
	interface Props {
		service: LoginService;
		/** Ce que la connexion permet de voir, ex. « Vos cours apparaîtront ici. » */
		description: string;
		children: Snippet;
		loading?: Snippet;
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
	<EmptyState icon={BookOpen} {title} {description} class={[compact && 'py-6', className]}>
		{#snippet action()}
			<ServiceConnect {service} size={compact ? 'sm' : 'md'} />
		{/snippet}
	</EmptyState>
{/if}
