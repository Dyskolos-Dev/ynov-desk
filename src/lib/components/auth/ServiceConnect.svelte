<script lang="ts">
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import LogIn from '@lucide/svelte/icons/log-in';

	import type { AuthService } from '#lib/api/types.js';
	import { Button } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { SERVICE_NAMES } from '#lib/utils/errors.js';

	/** Bouton « Se connecter à … » avec l'indication de la fenêtre SSO pendant la connexion. */
	interface Props {
		service: AuthService;
		variant?: 'primary' | 'secondary';
		size?: 'sm' | 'md';
	}

	let { service, variant = 'primary', size = 'md' }: Props = $props();

	const pending = $derived(session.pending === service);
</script>

<div class="flex flex-col items-center gap-2">
	<Button
		{variant}
		{size}
		loading={pending}
		disabled={session.busy && !pending}
		onclick={() => void session.login(service)}
	>
		{#if !pending}<LogIn size={16} aria-hidden="true" />{/if}
		Se connecter à {SERVICE_NAMES[service]}
	</Button>
	{#if pending}
		<p class="flex items-center gap-1.5 text-[13px] text-muted" role="status">
			<ExternalLink size={13} aria-hidden="true" />
			Terminez la connexion dans la fenêtre qui vient de s'ouvrir.
		</p>
	{/if}
</div>
