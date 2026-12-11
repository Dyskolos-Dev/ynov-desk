<script lang="ts">
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import KeyRound from '@lucide/svelte/icons/key-round';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';

	import type { YnovSsoStatus } from '#lib/api/types.js';
	import { Skeleton, TextField } from '#lib/components/ui/index.js';

	import StepHeader from './StepHeader.svelte';

	/**
	 * Étape « Compte YNOV ». Le mot de passe saisi vit seulement dans l'assistant, jusqu'à son
	 * enregistrement dans le Gestionnaire d'identification (il est alors effacé).
	 */
	interface Props {
		/** Compte enregistré ; `null` pendant la lecture. */
		status: YnovSsoStatus | null;
		email: string;
		password: string;
		emailError: string | null;
		passwordError: string | null;
		/** Erreur du backend (lecture ou enregistrement). */
		error: string | null;
	}

	let {
		status,
		email = $bindable(),
		password = $bindable(),
		emailError,
		passwordError,
		error
	}: Props = $props();

	const services = ['Extranet', 'Hyperplanning', 'Messagerie', 'Teams', 'OneDrive'];
</script>

<div class="space-y-6">
	<StepHeader
		icon={KeyRound}
		color="indigo"
		title="Votre compte YNOV"
		description="Ynov Desktop s'en sert pour vous connecter tout seul aux sites de l'école, au lieu de vous redemander vos identifiants."
		optional
	/>

	<ul class="flex flex-wrap gap-1.5" aria-label="Sites connectés avec ce compte">
		{#each services as service (service)}
			<li
				class="flex items-center gap-1 rounded-pill bg-primary-soft px-2.5 py-1 text-caption font-medium text-primary-soft-foreground"
			>
				<CircleCheck size={13} aria-hidden="true" />
				{service}
			</li>
		{/each}
	</ul>

	{#if status === null && !error}
		<div class="space-y-3">
			<Skeleton class="h-9 w-full" />
			<Skeleton class="h-9 w-full" />
		</div>
	{:else}
		<div class="space-y-4">
			{#if status?.email}
				<p
					class="flex items-center gap-2 rounded-control bg-success-soft px-3 py-2 text-caption text-success-soft-foreground"
					role="status"
				>
					<CircleCheck size={15} aria-hidden="true" />
					Compte enregistré : {status.email}. Modifiez-le ci-dessous, ou continuez.
				</p>
			{/if}
			<TextField
				label="Adresse e-mail YNOV"
				type="email"
				inputmode="email"
				spellcheck={false}
				autocomplete="username"
				bind:value={email}
				placeholder="prenom.nom@ynov.com"
				error={emailError}
			/>
			<TextField
				label="Mot de passe"
				type="password"
				autocomplete="current-password"
				bind:value={password}
				placeholder={status?.hasPassword ? '••••••••' : ''}
				error={passwordError}
				hint={status?.hasPassword
					? 'Laissez vide pour garder le mot de passe enregistré.'
					: undefined}
			/>
			{#if error}
				<p class="text-caption text-danger" role="alert">{error}</p>
			{/if}
		</div>
	{/if}

	<p class="flex items-start gap-2 text-caption text-muted">
		<ShieldCheck size={15} class="mt-0.5 shrink-0" aria-hidden="true" />
		<span>
			Rangé dans le Gestionnaire d'identification de Windows, jamais dans les données de
			l'application, et saisi seulement sur les pages de connexion YNOV et Microsoft. La
			validation en deux étapes (Authenticator, code) reste à faire vous-même.
		</span>
	</p>
</div>
