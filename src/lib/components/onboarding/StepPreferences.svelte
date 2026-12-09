<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Check from '@lucide/svelte/icons/check';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Moon from '@lucide/svelte/icons/moon';
	import Palette from '@lucide/svelte/icons/palette';
	import Sun from '@lucide/svelte/icons/sun';

	import type { Accent, Settings, Theme } from '#lib/api/types.js';
	import { ACCENTS } from '#lib/appearance.js';
	import { Badge, Button, ProgressBar, Segmented, Switch } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	import StepHeader from './StepHeader.svelte';

	/** Étape « Préférences » : chaque choix est enregistré et appliqué aussitôt (aperçu en direct). */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const themes: { value: Theme; label: string; icon: LucideIcon }[] = [
		{ value: 'system', label: 'Système', icon: Monitor },
		{ value: 'light', label: 'Clair', icon: Sun },
		{ value: 'dark', label: 'Sombre', icon: Moon }
	];

	const id = $props.id();
	let swatches: HTMLButtonElement[] = $state([]);

	function chooseAccent(accent: Accent) {
		if (accent !== current.accent) void settings.update({ accent });
	}

	/** Flèches, Début/Fin : navigation au clavier entre les couleurs (groupe de boutons radio). */
	function onAccentKeydown(event: KeyboardEvent, index: number) {
		const last = ACCENTS.length - 1;
		let next: number | null = null;
		if (event.key === 'ArrowRight' || event.key === 'ArrowDown')
			next = index === last ? 0 : index + 1;
		else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp')
			next = index === 0 ? last : index - 1;
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = last;
		if (next === null) return;
		event.preventDefault();
		const accent = ACCENTS[next];
		if (!accent) return;
		chooseAccent(accent.value);
		swatches[next]?.focus();
	}
</script>

<div class="space-y-6">
	<StepHeader
		icon={Palette}
		title="À votre goût"
		description="Choisissez l'allure de l'application et son comportement. Tout s'applique tout de suite et se change à tout moment dans Paramètres."
	/>

	<div class="grid gap-5 sm:grid-cols-[1fr_auto]">
		<div class="space-y-5">
			<div class="space-y-2">
				<p class="text-sm font-medium">Thème</p>
				<Segmented
					label="Thème"
					options={themes}
					value={current.theme}
					onchange={(theme: Theme) => {
						if (theme !== current.theme) void settings.update({ theme });
					}}
				/>
			</div>

			<div class="space-y-2">
				<p class="text-sm font-medium" id="{id}-accent">Couleur d'accent</p>
				<div class="flex flex-wrap gap-2" role="radiogroup" aria-labelledby="{id}-accent">
					{#each ACCENTS as accent, index (accent.value)}
						{@const selected = current.accent === accent.value}
						<!-- data-accent : la pastille prend les couleurs de son accent (voir app.css). -->
						<button
							bind:this={swatches[index]}
							type="button"
							role="radio"
							aria-checked={selected}
							aria-label={accent.label}
							title={accent.label}
							tabindex={selected ? 0 : -1}
							data-accent={accent.value}
							onclick={() => chooseAccent(accent.value)}
							onkeydown={(event) => onAccentKeydown(event, index)}
							class={[
								'flex size-8 items-center justify-center rounded-full bg-primary text-primary-foreground shadow-card ring-offset-2 ring-offset-surface transition-[box-shadow,scale] duration-150 hover:scale-110',
								selected ? 'ring-2 ring-primary' : 'hover:ring-2 hover:ring-border'
							]}
						>
							{#if selected}
								<Check size={16} strokeWidth={2.5} aria-hidden="true" />
							{/if}
						</button>
					{/each}
				</div>
			</div>
		</div>

		<!-- Aperçu en direct : il suit le thème et l'accent choisis. -->
		<div
			class="preview w-full space-y-3 rounded-card border border-border p-4 shadow-card sm:w-52"
			aria-hidden="true"
		>
			<div class="flex items-center justify-between">
				<span class="text-label font-semibold tracking-wide text-muted uppercase">
					Aperçu
				</span>
				<Badge variant="primary">Nouveau</Badge>
			</div>
			<p class="text-sm font-semibold">Devoir à rendre</p>
			<ProgressBar value={68} label="Aperçu" />
			<div class="flex items-center gap-2">
				<Button size="sm" tabindex={-1}>Ouvrir</Button>
				<span class="text-caption font-medium text-primary">Voir tout</span>
			</div>
		</div>
	</div>

	<div class="space-y-4 border-t border-border pt-5">
		<Switch
			label="Lancer Ynov Desktop au démarrage de Windows"
			description="Il démarre réduit dans la zone de notification, prêt à vous prévenir."
			checked={current.launchAtStartup}
			disabled={settings.saving}
			onchange={(checked: boolean) => void settings.update({ launchAtStartup: checked })}
		/>
		<Switch
			label="Notifications Windows"
			description="Rappel avant les cours, devoirs à rendre, nouvelles notes. Le détail se règle dans Paramètres."
			checked={current.notificationsEnabled}
			disabled={settings.saving}
			onchange={(checked: boolean) => void settings.update({ notificationsEnabled: checked })}
		/>
	</div>
	{#if settings.error}
		<p class="text-caption text-danger" role="alert">{settings.error.message}</p>
	{/if}
</div>

<style>
	.preview {
		background: linear-gradient(
			160deg,
			color-mix(in oklch, var(--primary-soft) 70%, var(--surface)) 0%,
			var(--surface) 70%
		);
		transition: background 200ms;
	}
</style>
