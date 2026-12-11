<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Plus from '@lucide/svelte/icons/plus';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Rss from '@lucide/svelte/icons/rss';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';

	import { addIcalSubscription, removeIcalSubscription } from '#lib/api/index.js';
	import type { IcalSubscription } from '#lib/api/types.js';
	import {
		COLOR_NAMES,
		paletteEventColor,
		SUBSCRIPTION_COLORS
	} from '#lib/components/courses/colors.js';
	import {
		Button,
		Dialog,
		EmptyState,
		ErrorState,
		Skeleton,
		TextField
	} from '#lib/components/ui/index.js';
	import { toast } from '#lib/stores/toast.svelte.js';
	import { describeError } from '#lib/utils/errors.js';
	import { formatRelative, parseDate } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';

	interface Props {
		open: boolean;
		onclose: () => void;
		subscriptions: Resource<IcalSubscription[]>;
		/** Une actualisation des calendriers est en cours. */
		refreshing: boolean;
		onrefresh: () => void;
		/** Un abonnement a été ajouté ou supprimé : recharger les événements. */
		onchanged: () => void;
	}

	let { open, onclose, subscriptions, refreshing, onrefresh, onchanged }: Props = $props();

	let name = $state('');
	let url = $state('');
	/** Couleurs de la DA ; Hyperplanning (bleu) d'abord. */
	let color = $state(SUBSCRIPTION_COLORS[0] ?? '#0a84ff');
	let adding = $state(false);
	let formError = $state<string | null>(null);
	let confirmingId = $state<string | null>(null);
	let removingId = $state<string | null>(null);

	const colorId = $props.id();

	const urlError = $derived.by(() => {
		const value = url.trim();
		if (!value) return null;
		try {
			const parsed = new URL(value.replace(/^webcal:/i, 'https:'));
			return parsed.protocol === 'http:' || parsed.protocol === 'https:'
				? null
				: "L'adresse doit commencer par https://";
		} catch {
			return "Cette adresse n'est pas valide.";
		}
	});

	async function add(event: SubmitEvent) {
		event.preventDefault();
		if (!name.trim() || !url.trim() || urlError) return;
		adding = true;
		formError = null;
		try {
			// Les liens « webcal:// » d'Hyperplanning sont des liens https.
			const created = await addIcalSubscription(
				name.trim(),
				url.trim().replace(/^webcal:/i, 'https:'),
				color
			);
			toast.success('Abonnement ajouté', { message: created.name });
			name = '';
			url = '';
			void subscriptions.load();
			onchanged();
		} catch (error) {
			formError = describeError(error).message;
		} finally {
			adding = false;
		}
	}

	async function remove(subscription: IcalSubscription) {
		removingId = subscription.id;
		try {
			await removeIcalSubscription(subscription.id);
			toast.info('Abonnement supprimé', { message: subscription.name });
			void subscriptions.load();
			onchanged();
		} catch (error) {
			toast.error('Suppression impossible', error);
		} finally {
			removingId = null;
			confirmingId = null;
		}
	}
</script>

<Dialog
	{open}
	{onclose}
	title="Abonnements iCal"
	description="Ajoutez votre emploi du temps Hyperplanning ou tout autre calendrier au format iCal."
	class="max-w-xl"
>
	<section aria-label="Abonnements existants">
		{#if subscriptions.data}
			{#if subscriptions.data.length === 0}
				<EmptyState
					icon={Rss}
					title="Aucun abonnement"
					description="Les abonnements ajoutés ici s'affichent dans le calendrier et se mettent à jour automatiquement."
					class="py-6"
				/>
			{:else}
				<ul class="divide-y divide-border overflow-hidden rounded-card bg-surface-muted">
					{#each subscriptions.data as subscription (subscription.id)}
						{@const synced = parseDate(subscription.lastSyncAt)}
						<li class="flex items-center gap-3 py-3 pr-3 pl-3.5">
							<span
								class="w-1.5 shrink-0 self-stretch rounded-pill"
								style:background={paletteEventColor(subscription.color)}
								aria-hidden="true"
							></span>
							<div class="min-w-0 flex-1">
								<p class="truncate text-[15px] font-semibold">
									{subscription.name}
								</p>
								<p class="truncate text-xs text-muted" title={subscription.url}>
									{subscription.url}
								</p>
								{#if subscription.lastError}
									<p class="mt-0.5 flex items-center gap-1 text-xs text-danger">
										<TriangleAlert size={12} aria-hidden="true" />
										{subscription.lastError}
									</p>
								{:else if synced}
									<p class="mt-0.5 text-xs text-muted">
										Mis à jour {formatRelative(synced)}
									</p>
								{/if}
							</div>
							{#if confirmingId === subscription.id}
								<Button
									variant="danger"
									size="sm"
									loading={removingId === subscription.id}
									onclick={() => void remove(subscription)}
								>
									Supprimer
								</Button>
								<Button
									variant="ghost"
									size="sm"
									onclick={() => (confirmingId = null)}
								>
									Annuler
								</Button>
							{:else}
								<Button
									variant="ghost"
									size="icon"
									class="text-muted hover:bg-danger-soft hover:text-danger-soft-foreground"
									aria-label="Supprimer l'abonnement {subscription.name}"
									title="Supprimer"
									onclick={() => (confirmingId = subscription.id)}
								>
									<Trash2 size={15} aria-hidden="true" />
								</Button>
							{/if}
						</li>
					{/each}
				</ul>
				<div class="mt-2 flex justify-end">
					<Button variant="ghost" size="sm" loading={refreshing} onclick={onrefresh}>
						{#if !refreshing}<RefreshCw size={14} aria-hidden="true" />{/if}
						Actualiser maintenant
					</Button>
				</div>
			{/if}
		{:else if subscriptions.error}
			<ErrorState
				error={subscriptions.error}
				compact
				retrying={subscriptions.loading}
				onretry={() => void subscriptions.load()}
			/>
		{:else}
			<div class="space-y-3" aria-busy="true">
				<Skeleton class="h-14 w-full rounded-card" />
				<Skeleton class="h-14 w-full rounded-card" />
			</div>
		{/if}
	</section>

	<form class="mt-5 space-y-4 border-t border-border pt-5" onsubmit={add}>
		<h3 class="font-display text-heading font-semibold tracking-tight">
			Ajouter un abonnement
		</h3>
		<TextField
			label="Nom"
			bind:value={name}
			placeholder="Emploi du temps"
			required
			maxlength={80}
		/>
		<TextField
			label="Adresse du calendrier"
			type="url"
			inputmode="url"
			spellcheck={false}
			autocomplete="off"
			bind:value={url}
			placeholder="https://…"
			hint="Collez ici le lien iCal Hyperplanning de votre emploi du temps (ou de tout autre agenda)."
			error={urlError}
			required
		/>
		<fieldset>
			<legend class="mb-1.5 text-sm font-medium">Couleur</legend>
			<div class="flex flex-wrap items-center gap-2">
				{#each SUBSCRIPTION_COLORS as preset (preset)}
					<button
						type="button"
						class="flex size-7 items-center justify-center rounded-full ring-offset-2 ring-offset-surface-raised transition-shadow"
						class:ring-2={color === preset}
						style:background={preset}
						style:--tw-ring-color={preset}
						title={COLOR_NAMES[preset]}
						aria-label="Couleur {COLOR_NAMES[preset] ?? preset}"
						aria-pressed={color === preset}
						onclick={() => (color = preset)}
					>
						{#if color === preset}<Check
								size={14}
								class="text-white"
								aria-hidden="true"
							/>{/if}
					</button>
				{/each}
				<label
					for={colorId}
					class="ml-1 flex items-center gap-2 text-caption text-muted"
					title="Couleur personnalisée"
				>
					<input
						id={colorId}
						type="color"
						bind:value={color}
						class="size-7 cursor-pointer rounded-full border border-border bg-transparent p-0"
					/>
					Personnalisée
				</label>
			</div>
		</fieldset>
		{#if formError}
			<p class="text-caption text-danger" role="alert">{formError}</p>
		{/if}
		<div class="flex justify-end">
			<Button
				type="submit"
				loading={adding}
				disabled={!name.trim() || !url.trim() || !!urlError}
			>
				{#if !adding}<Plus size={16} aria-hidden="true" />{/if}
				Ajouter
			</Button>
		</div>
	</form>
</Dialog>
