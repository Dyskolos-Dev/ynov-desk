<script lang="ts">
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import LogIn from '@lucide/svelte/icons/log-in';

	import { Button } from '#lib/components/ui/index.js';
	import { session, type LoginService } from '#lib/stores/session.svelte.js';
	import { SERVICE_NAMES } from '#lib/utils/errors.js';

	/**
	 * Bouton « Se connecter à … » (pilule de la DA ; le principal porte le halo bleu) avec
	 * l'indication de la fenêtre SSO pendant la connexion. `lg` (44 px) : action principale d'un
	 * écran, avec le halo complet.
	 */
	interface Props {
		service: LoginService;
		variant?: 'primary' | 'secondary';
		size?: 'sm' | 'md' | 'lg';
	}

	let { service, variant = 'primary', size = 'md' }: Props = $props();

	const pending = $derived(session.pending === service);
</script>

<div class="flex flex-col items-center gap-2.5">
	<Button
		{variant}
		{size}
		loading={pending}
		disabled={session.busy && !pending}
		class={size === 'lg' && variant === 'primary'
			? 'shadow-halo! disabled:shadow-none!'
			: undefined}
		onclick={() => void session.login(service)}
	>
		{#if !pending}<LogIn size={size === 'lg' ? 18 : 16} aria-hidden="true" />{/if}
		Se connecter à {SERVICE_NAMES[service]}
	</Button>
	{#if pending}
		<p class="flex items-center gap-1.5 text-[13px] text-muted" role="status">
			<ExternalLink size={13} aria-hidden="true" />
			Terminez la connexion dans la fenêtre qui vient de s'ouvrir.
		</p>
	{/if}
</div>
