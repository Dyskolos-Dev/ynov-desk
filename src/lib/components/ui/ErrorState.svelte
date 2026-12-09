<script lang="ts">
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import Construction from '@lucide/svelte/icons/construction';
	import LogIn from '@lucide/svelte/icons/log-in';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import WifiOff from '@lucide/svelte/icons/wifi-off';
	import type { ClassValue } from 'svelte/elements';

	import type { AuthService } from '#lib/api/types.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { describeError, SERVICE_NAMES } from '#lib/utils/errors.js';

	import Button from './Button.svelte';
	import EmptyState from './EmptyState.svelte';

	interface Props {
		error: unknown;
		/** Service concerné : propose de s'y reconnecter si la session a expiré. */
		service?: AuthService;
		onretry?: () => void;
		/** Le chargement relancé par « Réessayer » est en cours. */
		retrying?: boolean;
		/** Version compacte, pour l'intérieur d'une carte. */
		compact?: boolean;
		class?: ClassValue;
	}

	let {
		error,
		service,
		onretry,
		retrying = false,
		compact = false,
		class: className
	}: Props = $props();

	const view = $derived(describeError(error, service));
	const icon = $derived(
		view.kind === 'notImplemented'
			? Construction
			: view.kind === 'notAuthenticated'
				? LogIn
				: view.kind === 'network'
					? WifiOff
					: CircleAlert
	);
	// Fonction absente : neutre ; session expirée : invitation (accent) ; réseau : avertissement.
	const tone = $derived(
		view.kind === 'notImplemented'
			? 'neutral'
			: view.kind === 'notAuthenticated'
				? 'primary'
				: view.kind === 'network'
					? 'warning'
					: 'danger'
	);
	// Seul Moodle se connecte depuis Ynov Desktop (l'extranet se connecte dans son site intégré).
	const loginService = $derived(
		view.kind === 'notAuthenticated' && service === 'moodle' ? service : undefined
	);
	const canRetry = $derived(view.retryable && onretry !== undefined);
</script>

{#snippet actions()}
	{#if loginService}
		{@const target = loginService}
		<Button
			size="sm"
			loading={session.pending === target}
			onclick={() => void session.login(target)}
		>
			Se connecter à {SERVICE_NAMES[target]}
		</Button>
	{:else if canRetry}
		<Button variant="secondary" size="sm" loading={retrying} onclick={onretry}>
			{#if !retrying}<RefreshCw size={14} aria-hidden="true" />{/if}
			Réessayer
		</Button>
	{/if}
{/snippet}

<div role={view.kind === 'notImplemented' ? undefined : 'alert'} class="contents">
	<EmptyState
		{icon}
		{tone}
		title={view.title}
		description={view.message}
		action={loginService || canRetry ? actions : undefined}
		class={[compact && 'py-6', className]}
	/>
</div>
