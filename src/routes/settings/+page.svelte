<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Moon from '@lucide/svelte/icons/moon';
	import LogOut from '@lucide/svelte/icons/log-out';
	import Monitor from '@lucide/svelte/icons/monitor';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Sun from '@lucide/svelte/icons/sun';

	import type { Theme } from '#lib/api/types.js';
	import ServiceConnect from '#lib/components/auth/ServiceConnect.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import YnovAccountCard from '#lib/components/settings/YnovAccountCard.svelte';
	import {
		Badge,
		Button,
		Card,
		ProgressBar,
		Skeleton,
		Switch,
		TextField
	} from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { updates } from '#lib/stores/updates.svelte.js';
	import { formatRelative, parseDate } from '#lib/utils/format.js';

	const themes: { value: Theme; label: string; icon: LucideIcon }[] = [
		{ value: 'system', label: 'Système', icon: Monitor },
		{ value: 'light', label: 'Clair', icon: Sun },
		{ value: 'dark', label: 'Sombre', icon: Moon }
	];

	// --- Adresses des services ------------------------------------------------

	let moodleUrl = $state('');
	let extranetUrl = $state('');
	let hyperplanningUrl = $state('');
	let urlsSaved = $state(false);
	// Dernières valeurs enregistrées recopiées dans les champs (pour ne pas écraser une saisie
	// en cours quand un autre réglage est enregistré).
	let syncedMoodleUrl: string | null = null;
	let syncedExtranetUrl: string | null = null;
	let syncedHyperplanningUrl: string | null | undefined = undefined;

	$effect(() => {
		const current = settings.current;
		if (!current) return;
		if (current.moodleBaseUrl !== syncedMoodleUrl) {
			syncedMoodleUrl = current.moodleBaseUrl;
			moodleUrl = current.moodleBaseUrl;
		}
		if (current.extranetBaseUrl !== syncedExtranetUrl) {
			syncedExtranetUrl = current.extranetBaseUrl;
			extranetUrl = current.extranetBaseUrl;
		}
		if (current.hyperplanningUrl !== syncedHyperplanningUrl) {
			syncedHyperplanningUrl = current.hyperplanningUrl;
			hyperplanningUrl = current.hyperplanningUrl ?? '';
		}
	});

	const urlsDirty = $derived(
		settings.current !== null &&
			(moodleUrl.trim() !== settings.current.moodleBaseUrl ||
				extranetUrl.trim() !== settings.current.extranetBaseUrl ||
				hyperplanningUrl.trim() !== (settings.current.hyperplanningUrl ?? ''))
	);

	async function saveUrls(event: SubmitEvent) {
		event.preventDefault();
		urlsSaved = false;
		urlsSaved = await settings.update({
			moodleBaseUrl: moodleUrl,
			extranetBaseUrl: extranetUrl,
			hyperplanningUrl: hyperplanningUrl.trim() || null
		});
		if (urlsSaved) {
			// Les valeurs normalisées par le backend (sans « / » final) remplacent la saisie.
			moodleUrl = settings.current?.moodleBaseUrl ?? moodleUrl;
			extranetUrl = settings.current?.extranetBaseUrl ?? extranetUrl;
			hyperplanningUrl = settings.current?.hyperplanningUrl ?? '';
		}
	}

	// --- Comptes ---------------------------------------------------------------

	// L'extranet et Hyperplanning n'y figurent pas : on s'y connecte sur le site, dans sa page.
	const accounts = $derived([
		{ service: 'moodle' as const, name: 'Moodle', session: session.auth.moodle }
	]);

	function formatDate(iso: string): string {
		const date = new Date(iso);
		return Number.isNaN(date.getTime())
			? iso
			: new Intl.DateTimeFormat('fr-FR', { dateStyle: 'long' }).format(date);
	}
</script>

<PageHeader title="Paramètres" description="Apparence, démarrage, comptes et mises à jour." />

{#if settings.current}
	{@const current = settings.current}
	<div class="space-y-5">
		{#if settings.error && !urlsDirty}
			<p
				class="rounded-control border border-danger/30 bg-danger-soft px-4 py-3 text-sm text-danger-soft-foreground"
				role="alert"
			>
				{settings.error.message}
			</p>
		{/if}

		<Card
			title="Apparence"
			description="Le thème Système suit le mode clair ou sombre de Windows."
		>
			<div
				class="inline-flex rounded-control border border-border bg-surface-muted p-1"
				role="radiogroup"
				aria-label="Thème"
			>
				{#each themes as theme (theme.value)}
					{@const selected = current.theme === theme.value}
					<button
						type="button"
						role="radio"
						aria-checked={selected}
						disabled={settings.saving}
						onclick={() => void settings.update({ theme: theme.value })}
						class={[
							'flex items-center gap-2 rounded-md px-3.5 py-1.5 text-sm font-medium transition-colors',
							selected
								? 'bg-surface text-foreground shadow-card'
								: 'text-muted hover:text-foreground'
						]}
					>
						<theme.icon size={16} aria-hidden="true" />
						{theme.label}
					</button>
				{/each}
			</div>
		</Card>

		<Card title="Démarrage et fenêtre">
			<div class="space-y-5">
				<Switch
					label="Lancer Ynov Desk au démarrage de Windows"
					description="L'application démarre réduite dans la zone de notification."
					checked={current.launchAtStartup}
					disabled={settings.saving}
					onchange={(checked: boolean) =>
						void settings.update({ launchAtStartup: checked })}
				/>
				<Switch
					label="Garder Ynov Desk ouvert à la fermeture de la fenêtre"
					description="La fenêtre se réduit dans la zone de notification ; « Quitter » depuis l'icône ferme l'application."
					checked={current.closeToTray}
					disabled={settings.saving}
					onchange={(checked: boolean) => void settings.update({ closeToTray: checked })}
				/>
			</div>
		</Card>

		<Card
			title="Adresses des services"
			description="Moodle et l'extranet : à modifier seulement si votre établissement utilise d'autres adresses."
		>
			<form class="space-y-4" onsubmit={saveUrls}>
				<TextField
					label="Adresse de Moodle"
					type="url"
					inputmode="url"
					spellcheck={false}
					autocomplete="off"
					bind:value={moodleUrl}
					placeholder="https://moodle.learn.ynov.com"
				/>
				<TextField
					label="Adresse de l'extranet"
					type="url"
					inputmode="url"
					spellcheck={false}
					autocomplete="off"
					bind:value={extranetUrl}
					placeholder="https://extranet.ynov.com"
					hint="Page affichée dans la rubrique Extranet."
				/>
				<TextField
					label="Hyperplanning (notes)"
					type="url"
					inputmode="url"
					spellcheck={false}
					autocomplete="off"
					bind:value={hyperplanningUrl}
					placeholder="https://…index-education.net/hp/etudiant"
					hint="L'adresse de la page Hyperplanning où vous consultez vos notes."
				/>
				{#if settings.error && urlsDirty}
					<p class="text-[13px] text-danger" role="alert">{settings.error.message}</p>
				{/if}
				<div class="flex items-center gap-3">
					<Button type="submit" disabled={!urlsDirty} loading={settings.saving}>
						Enregistrer
					</Button>
					{#if urlsSaved && !urlsDirty}
						<span class="text-[13px] text-muted">Adresses enregistrées.</span>
					{/if}
				</div>
			</form>
		</Card>
	</div>
{:else if settings.error}
	<Card>
		<div class="flex items-center justify-between gap-4">
			<p class="text-sm text-danger" role="alert">{settings.error.message}</p>
			<Button variant="secondary" onclick={() => void settings.load()}>Réessayer</Button>
		</div>
	</Card>
{:else}
	<div class="space-y-5">
		{#each { length: 3 }, index (index)}
			<Card>
				<Skeleton class="mb-4 h-5 w-40" />
				<Skeleton lines={2} />
			</Card>
		{/each}
	</div>
{/if}

<div class="mt-5 space-y-5">
	<Card
		title="Comptes"
		description="Connexion à Moodle. L'extranet et Hyperplanning se connectent directement sur leur page, dans Ynov Desk, et restent connectés d'un lancement à l'autre (voir Compte YNOV ci-dessous pour remplir cette connexion automatiquement)."
	>
		<ul class="divide-y divide-border">
			{#each accounts as account (account.service)}
				{@const since = parseDate(account.session?.authenticatedAt)}
				<li class="flex items-center gap-4 py-3 first:pt-0 last:pb-0">
					<div class="min-w-0 flex-1">
						<p class="text-sm font-medium">{account.name}</p>
						{#if !session.ready}
							<Skeleton class="mt-1 h-3 w-40" />
						{:else if account.session}
							<p class="truncate text-[13px] text-muted">
								{account.session.fullName ?? account.session.username ?? 'Connecté'}
								{#if since}· connecté {formatRelative(since)}{/if}
							</p>
						{:else}
							<p class="text-[13px] text-muted">Non connecté</p>
						{/if}
					</div>
					{#if session.ready}
						{#if account.session}
							<Button
								variant="secondary"
								size="sm"
								loading={session.pending === account.service}
								disabled={session.busy && session.pending !== account.service}
								onclick={() => void session.logout(account.service)}
							>
								{#if session.pending !== account.service}<LogOut
										size={14}
										aria-hidden="true"
									/>{/if}
								Se déconnecter
							</Button>
						{:else}
							<ServiceConnect service={account.service} size="sm" />
						{/if}
					{/if}
				</li>
			{/each}
		</ul>
	</Card>

	<YnovAccountCard />

	<Card title="Mises à jour">
		{#snippet actions()}
			<Button
				variant="secondary"
				size="sm"
				loading={updates.checking}
				disabled={updates.installing}
				onclick={() => void updates.check()}
			>
				{#if !updates.checking}<RefreshCw size={14} aria-hidden="true" />{/if}
				Rechercher des mises à jour
			</Button>
		{/snippet}

		<div class="space-y-4">
			<p class="text-sm">
				Version installée :
				{#if updates.currentVersion}
					<span class="font-medium">{updates.currentVersion}</span>
				{:else}
					<Skeleton class="inline-block h-4 w-12 align-middle" />
				{/if}
			</p>

			{#if updates.error}
				<p class="text-[13px] text-danger" role="alert">{updates.error.message}</p>
			{/if}

			{#if updates.available && updates.info}
				{@const info = updates.info}
				<div class="space-y-3 rounded-control border border-border bg-surface-muted p-4">
					<div class="flex flex-wrap items-center gap-2">
						<Badge variant="primary">Nouvelle version</Badge>
						<span class="text-sm font-medium">Ynov Desk {info.version}</span>
						{#if info.date}
							<span class="text-[13px] text-muted">
								publiée le {formatDate(info.date)}
							</span>
						{/if}
					</div>
					{#if info.notes}
						<p class="text-[13px] whitespace-pre-line text-muted" data-selectable>
							{info.notes}
						</p>
					{/if}
					{#if updates.downloaded}
						<div class="flex flex-wrap items-center gap-3">
							<p class="text-[13px] text-muted" role="status">
								Mise à jour téléchargée : l'installation est en cours et
								l'application va redémarrer.
							</p>
							<Button
								size="sm"
								variant="secondary"
								onclick={() => void updates.restart()}
							>
								Redémarrer
							</Button>
						</div>
					{:else if updates.installing}
						<div class="space-y-1.5" role="status">
							<p class="text-[13px] text-muted">
								{updates.progressPercent === null
									? 'Téléchargement de la mise à jour…'
									: `Téléchargement : ${updates.progressPercent} %`}
							</p>
							<ProgressBar
								value={updates.progressPercent}
								label="Téléchargement de la mise à jour"
							/>
						</div>
					{:else}
						<Button onclick={() => void updates.install()}>
							Installer et redémarrer
						</Button>
					{/if}
				</div>
			{:else if updates.info && !updates.error}
				<Badge variant="success" dot>Ynov Desk est à jour</Badge>
			{/if}
		</div>
	</Card>
</div>
