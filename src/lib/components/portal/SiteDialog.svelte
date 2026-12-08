<script lang="ts">
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import { untrack } from 'svelte';

	import type { CustomSite, SiteId } from '#lib/api/types.js';
	import { Button, Dialog, TextField } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	import {
		DEFAULT_SITE_ICON,
		MAX_CUSTOM_SITES,
		MAX_SITE_NAME_LENGTH,
		SITE_ICONS,
		newCustomSiteId,
		presetUrlPatch,
		siteNameError,
		siteUrlError,
		type Site
	} from './sites.js';

	/**
	 * Fenêtre d'un site intégré, ouverte par le bouton « + » de la barre latérale, Paramètres →
	 * Sites et la barre d'outils d'un site :
	 * - sans `site` : ajout d'un site (nom, adresse `https://`, icône) ;
	 * - avec un site ajouté : modification de son nom, de son adresse et de son icône ;
	 * - avec un site préréglé : modification de son adresse, « Réinitialiser » rend celle par
	 *   défaut.
	 */
	interface Props {
		open: boolean;
		onclose: () => void;
		/** Site à modifier ; `null` : ajout d'un site. */
		site?: Site | null;
		/** Appelé après l'enregistrement, avec l'identifiant du site. */
		onsaved?: (id: SiteId) => void;
	}

	let { open, onclose, site = null, onsaved }: Props = $props();

	const id = $props.id();

	let name = $state('');
	let url = $state('');
	let icon = $state<string>(DEFAULT_SITE_ICON);
	let nameError = $state<string | null>(null);
	let urlError = $state<string | null>(null);
	let formError = $state<string | null>(null);

	const preset = $derived(site?.preset ?? null);
	const title = $derived(
		preset ? `Adresse : ${preset.label}` : site ? 'Modifier le site' : 'Ajouter un site'
	);
	const description = $derived(
		preset
			? (preset.urlHint ??
					"Page ouverte dans la rubrique. « Réinitialiser » rend l'adresse par défaut.")
			: "Le site s'affiche dans Ynov Desktop, avec sa rubrique dans la barre latérale. La connexion Microsoft est partagée avec les autres sites."
	);

	// À chaque ouverture : champs remplis avec le site, ou vides pour un ajout.
	$effect(() => {
		if (!open) return;
		untrack(() => {
			name = site?.custom?.name ?? '';
			url = site?.url ?? '';
			icon = site?.custom?.icon ?? DEFAULT_SITE_ICON;
			nameError = null;
			urlError = null;
			formError = null;
		});
	});

	function failed(fallback: string) {
		formError = settings.error?.message ?? fallback;
	}

	async function savePreset(value: string | null) {
		if (!preset) return;
		const target = preset;
		if (await settings.update((latest) => presetUrlPatch(target, value, latest))) {
			onclose();
			onsaved?.(target.id);
		} else {
			failed("L'adresse n'a pas pu être enregistrée.");
		}
	}

	async function saveCustom() {
		nameError = siteNameError(name);
		urlError = siteUrlError(url);
		if (nameError || urlError) return;
		const entry: Omit<CustomSite, 'id'> = { name: name.trim(), url: url.trim(), icon };
		const editedId = site?.custom?.id ?? null;
		if (!editedId && (settings.current?.customSites.length ?? 0) >= MAX_CUSTOM_SITES) {
			formError = `Vous avez déjà ${MAX_CUSTOM_SITES} sites ajoutés : supprimez-en un dans Paramètres → Sites.`;
			return;
		}

		let savedId = editedId;
		const saved = await settings.update((latest) => {
			if (editedId) {
				return {
					customSites: latest.customSites.map((custom) =>
						custom.id === editedId ? { ...entry, id: editedId } : custom
					)
				};
			}
			savedId = newCustomSiteId(latest.customSites.map((custom) => custom.id));
			return { customSites: [...latest.customSites, { ...entry, id: savedId }] };
		});
		if (!saved) {
			failed("Le site n'a pas pu être enregistré.");
			return;
		}
		// Le backend écarte un site invalide au lieu de refuser tous les réglages.
		if (!savedId || !settings.current?.customSites.some((custom) => custom.id === savedId)) {
			formError = "Le site n'a pas été enregistré : vérifiez son nom et son adresse.";
			return;
		}
		onclose();
		onsaved?.(savedId);
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		formError = null;
		if (!preset) {
			void saveCustom();
			return;
		}
		const value = url.trim();
		// Adresses réglées dans `siteUrls` : mêmes règles que les sites ajoutés.
		const checked = preset.id !== 'extranet' && preset.id !== 'hyperplanning';
		urlError = value && checked ? siteUrlError(value) : null;
		if (!urlError) void savePreset(value || null);
	}
</script>

<Dialog {open} {onclose} {title} {description}>
	<form id="{id}-form" class="space-y-4" onsubmit={submit} novalidate>
		{#if !preset}
			<TextField
				label="Nom"
				autocomplete="off"
				maxlength={MAX_SITE_NAME_LENGTH}
				placeholder="Ex. Bibliothèque"
				error={nameError}
				bind:value={name}
			/>
		{/if}
		<TextField
			label="Adresse"
			type="url"
			inputmode="url"
			spellcheck={false}
			autocomplete="off"
			placeholder={preset?.placeholder ?? 'https://…'}
			hint={preset
				? preset.defaultUrl
					? `Par défaut : ${preset.defaultUrl}`
					: "Laissez vide pour retirer l'adresse : la page vous la redemandera."
				: "Copiez-la depuis la barre d'adresse de votre navigateur (https:// uniquement)."}
			error={urlError}
			bind:value={url}
		/>
		{#if !preset}
			<fieldset>
				<legend class="text-sm font-medium">Icône</legend>
				<div class="mt-1.5 grid grid-cols-10 gap-1">
					{#each SITE_ICONS as option (option.name)}
						<label
							title={option.label}
							class="flex aspect-square cursor-pointer items-center justify-center rounded-control border border-transparent text-muted transition-colors hover:bg-surface-hover hover:text-foreground has-checked:border-primary has-checked:bg-primary-soft has-checked:text-primary-soft-foreground has-focus-visible:outline-2 has-focus-visible:outline-ring"
						>
							<input
								type="radio"
								name="{id}-icon"
								value={option.name}
								aria-label={option.label}
								class="sr-only"
								bind:group={icon}
							/>
							<option.icon size={18} strokeWidth={1.75} aria-hidden="true" />
						</label>
					{/each}
				</div>
			</fieldset>
		{/if}
		{#if formError}
			<p class="text-[13px] text-danger" role="alert">{formError}</p>
		{/if}
	</form>

	{#snippet footer()}
		{#if preset?.defaultUrl}
			<Button
				variant="ghost"
				class="mr-auto"
				disabled={settings.saving}
				onclick={() => void savePreset(null)}
			>
				<RotateCcw size={14} aria-hidden="true" />
				Réinitialiser
			</Button>
		{/if}
		<Button variant="secondary" onclick={onclose}>Annuler</Button>
		<Button type="submit" form="{id}-form" loading={settings.saving}>
			{site ? 'Enregistrer' : 'Ajouter'}
		</Button>
	{/snippet}
</Dialog>
