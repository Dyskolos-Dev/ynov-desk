<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Moon from '@lucide/svelte/icons/moon';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Sun from '@lucide/svelte/icons/sun';
	import { getVersion } from '@tauri-apps/api/app';
	import { onMount } from 'svelte';

	import { checkUpdate, installUpdate, onUpdateProgress, toApiError } from '#lib/api/index.js';
	import type { Theme, UpdateInfo, UpdateProgress } from '#lib/api/types.js';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import {
		Badge,
		Button,
		Card,
		Skeleton,
		Spinner,
		Switch,
		TextField
	} from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	const themes: { value: Theme; label: string; icon: LucideIcon }[] = [
		{ value: 'system', label: 'Système', icon: Monitor },
		{ value: 'light', label: 'Clair', icon: Sun },
		{ value: 'dark', label: 'Sombre', icon: Moon }
	];

	// --- Adresses des services ------------------------------------------------

	let moodleUrl = $state('');
	let extranetUrl = $state('');
	let urlsSaved = $state(false);
	// Dernières valeurs enregistrées recopiées dans les champs (pour ne pas écraser une saisie
	// en cours quand un autre réglage est enregistré).
	let syncedMoodleUrl: string | null = null;
	let syncedExtranetUrl: string | null = null;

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
	});

	const urlsDirty = $derived(
		settings.current !== null &&
			(moodleUrl.trim() !== settings.current.moodleBaseUrl ||
				extranetUrl.trim() !== settings.current.extranetBaseUrl)
	);

	async function saveUrls(event: SubmitEvent) {
		event.preventDefault();
		urlsSaved = false;
		urlsSaved = await settings.update({
			moodleBaseUrl: moodleUrl,
			extranetBaseUrl: extranetUrl
		});
		if (urlsSaved) {
			// Les valeurs normalisées par le backend (sans « / » final) remplacent la saisie.
			moodleUrl = settings.current?.moodleBaseUrl ?? moodleUrl;
			extranetUrl = settings.current?.extranetBaseUrl ?? extranetUrl;
		}
	}

	// --- Mises à jour -----------------------------------------------------------

	let version = $state<string | null>(null);
	let checking = $state(false);
	let installing = $state(false);
	let updateInfo = $state<UpdateInfo | null>(null);
	let updateError = $state<string | null>(null);
	let progress = $state<UpdateProgress | null>(null);

	const progressPercent = $derived(
		progress?.total
			? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
			: null
	);

	onMount(() => {
		getVersion()
			.then((value) => (version = value))
			.catch((error: unknown) => console.warn('Version indisponible', error));

		let disposed = false;
		let unlisten: (() => void) | null = null;
		onUpdateProgress((value) => (progress = value))
			.then((stop) => {
				if (disposed) stop();
				else unlisten = stop;
			})
			.catch((error: unknown) => console.warn('Suivi de progression indisponible', error));

		return () => {
			disposed = true;
			unlisten?.();
		};
	});

	async function check() {
		checking = true;
		updateError = null;
		try {
			updateInfo = await checkUpdate();
		} catch (error) {
			updateInfo = null;
			updateError = toApiError('check_update', error).message;
		} finally {
			checking = false;
		}
	}

	async function install() {
		installing = true;
		updateError = null;
		progress = null;
		try {
			// En cas de succès, l'application se ferme pour installer puis redémarre.
			await installUpdate();
		} catch (error) {
			updateError = toApiError('install_update', error).message;
		} finally {
			installing = false;
		}
	}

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
			description="À modifier seulement si votre établissement utilise d'autres adresses."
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

		<Card title="Mises à jour">
			{#snippet actions()}
				<Button
					variant="secondary"
					size="sm"
					loading={checking}
					disabled={installing}
					onclick={check}
				>
					{#if !checking}<RefreshCw size={14} aria-hidden="true" />{/if}
					Rechercher des mises à jour
				</Button>
			{/snippet}

			<div class="space-y-4">
				<p class="text-sm">
					Version installée :
					{#if version}
						<span class="font-medium">{version}</span>
					{:else}
						<Skeleton class="inline-block h-4 w-12 align-middle" />
					{/if}
				</p>

				{#if updateError}
					<p class="text-[13px] text-danger" role="alert">{updateError}</p>
				{:else if updateInfo?.available}
					<div
						class="space-y-3 rounded-control border border-border bg-surface-muted p-4"
					>
						<div class="flex flex-wrap items-center gap-2">
							<Badge variant="primary">Nouvelle version</Badge>
							<span class="text-sm font-medium">Ynov Desk {updateInfo.version}</span>
							{#if updateInfo.date}
								<span class="text-[13px] text-muted">
									publiée le {formatDate(updateInfo.date)}
								</span>
							{/if}
						</div>
						{#if updateInfo.notes}
							<p class="text-[13px] whitespace-pre-line text-muted" data-selectable>
								{updateInfo.notes}
							</p>
						{/if}
						{#if installing}
							<div class="space-y-1.5">
								<div class="flex items-center gap-2 text-[13px] text-muted">
									<Spinner size="sm" />
									{progressPercent === null
										? 'Téléchargement de la mise à jour…'
										: `Téléchargement : ${progressPercent} %`}
								</div>
								<div class="h-1.5 overflow-hidden rounded-full bg-border">
									<div
										class="h-full rounded-full bg-primary transition-[width]"
										style:width="{progressPercent ?? 0}%"
									></div>
								</div>
							</div>
						{:else}
							<Button onclick={install}>Installer et redémarrer</Button>
						{/if}
					</div>
				{:else if updateInfo}
					<Badge variant="success" dot>Ynov Desk est à jour</Badge>
				{/if}
			</div>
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
