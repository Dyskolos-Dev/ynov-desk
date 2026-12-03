<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import type { AuthService } from '#lib/api/types.js';
	import { EmptyState } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';

	import ServiceConnect from './ServiceConnect.svelte';

	/**
	 * Affiche `children` si le service est connecté ; sinon une invitation à se connecter.
	 * Pendant la lecture initiale de l'état de connexion, affiche `loading`.
	 */
	interface Props {
		service: AuthService;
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

	const title = $derived(
		service === 'moodle' ? 'Connectez-vous à Moodle' : "Connectez-vous à l'extranet"
	);
</script>

{#if !session.ready}
	{@render loading?.()}
{:else if session.isConnected(service)}
	{@render children()}
{:else}
	<EmptyState
		icon={service === 'moodle' ? BookOpen : GraduationCap}
		{title}
		{description}
		class={[compact && 'py-6', className]}
	>
		{#snippet action()}
			<ServiceConnect {service} size={compact ? 'sm' : 'md'} />
		{/snippet}
	</EmptyState>
{/if}
