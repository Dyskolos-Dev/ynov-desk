<script lang="ts">
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import UserRound from '@lucide/svelte/icons/user-round';

	import { toApiError, ynovSsoClear, ynovSsoSave, ynovSsoStatus } from '#lib/api/index.js';
	import type { YnovSsoStatus } from '#lib/api/types.js';
	import { Badge, Button, Card, Skeleton, TextField } from '#lib/components/ui/index.js';

	// Le mot de passe enregistré ne revient jamais du backend : le champ reste vide, et le
	// laisser vide à l'enregistrement garde celui du Gestionnaire d'identification.
	let status = $state<YnovSsoStatus | null>(null);
	let email = $state('');
	let password = $state('');
	let error = $state<string | null>(null);
	let saving = $state(false);
	let clearing = $state(false);
	let saved = $state(false);

	const busy = $derived(saving || clearing);
	const dirty = $derived(
		status !== null && (email.trim() !== (status.email ?? '') || password !== '')
	);
	const canSave = $derived(
		dirty && email.trim() !== '' && (password !== '' || (status?.hasPassword ?? false))
	);

	function apply(next: YnovSsoStatus) {
		status = next;
		email = next.email ?? '';
		password = '';
	}

	async function load() {
		error = null;
		try {
			apply(await ynovSsoStatus());
		} catch (err) {
			error = toApiError('ynov_sso_status', err).message;
		}
	}

	$effect(() => {
		void load();
	});

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!canSave || busy) return;
		saving = true;
		saved = false;
		error = null;
		try {
			apply(await ynovSsoSave(email, password));
			saved = true;
		} catch (err) {
			error = toApiError('ynov_sso_save', err).message;
		} finally {
			saving = false;
		}
	}

	async function clear() {
		if (busy) return;
		clearing = true;
		saved = false;
		error = null;
		try {
			await ynovSsoClear();
			apply({ email: null, hasPassword: false });
		} catch (err) {
			error = toApiError('ynov_sso_clear', err).message;
		} finally {
			clearing = false;
		}
	}
</script>

<Card
	title="Compte YNOV"
	icon={UserRound}
	iconColor="indigo"
	description="Remplit automatiquement la connexion YNOV (adresse e-mail puis mot de passe) quand l'extranet ou Hyperplanning la demande, et connecte aussi Messagerie, Teams et OneDrive avec ce compte."
>
	{#snippet actions()}
		{#if status?.email}
			<Badge variant="success" dot>Enregistré</Badge>
		{/if}
	{/snippet}

	{#if status === null && error === null}
		<Skeleton class="mb-3 h-9 w-full" />
		<Skeleton class="h-9 w-full" />
	{:else if status === null}
		<div class="flex items-center justify-between gap-4">
			<p class="text-sm text-danger" role="alert">{error}</p>
			<Button variant="secondary" onclick={() => void load()}>Réessayer</Button>
		</div>
	{:else}
		<form class="space-y-4" onsubmit={save}>
			<TextField
				label="Adresse e-mail YNOV"
				type="email"
				inputmode="email"
				spellcheck={false}
				autocomplete="username"
				bind:value={email}
				placeholder="prenom.nom@ynov.com"
			/>
			<TextField
				label="Mot de passe"
				type="password"
				autocomplete="current-password"
				bind:value={password}
				placeholder={status.hasPassword ? '••••••••' : ''}
				hint={status.hasPassword
					? 'Mot de passe enregistré : laissez vide pour le garder.'
					: undefined}
			/>
			<p class="rounded-control bg-surface-muted px-3.5 py-2.5 text-caption text-muted">
				Les identifiants sont rangés dans le Gestionnaire d'identification Windows, jamais
				dans les données de l'application, et ne sont saisis que sur les pages de connexion
				sso.ynov.com et, pour Messagerie, Teams et OneDrive, login.microsoftonline.com. La
				validation en deux étapes (Microsoft Authenticator, code) reste à faire vous-même.
			</p>
			{#if error}
				<p class="text-caption text-danger" role="alert">{error}</p>
			{/if}
			<div class="flex flex-wrap items-center gap-3">
				<Button type="submit" disabled={!canSave || clearing} loading={saving}>
					Enregistrer
				</Button>
				{#if status.email || status.hasPassword}
					<Button
						variant="secondary"
						loading={clearing}
						disabled={saving}
						onclick={() => void clear()}
					>
						{#if !clearing}<Trash2 size={14} aria-hidden="true" />{/if}
						Effacer
					</Button>
				{/if}
				{#if saved && !dirty}
					<span class="text-caption text-muted" role="status">
						Compte YNOV enregistré.
					</span>
				{/if}
			</div>
		</form>
	{/if}
</Card>
