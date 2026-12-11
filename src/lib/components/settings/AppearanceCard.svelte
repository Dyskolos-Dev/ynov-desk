<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Check from '@lucide/svelte/icons/check';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Moon from '@lucide/svelte/icons/moon';
	import Sun from '@lucide/svelte/icons/sun';

	import type { Accent, Density, Settings, TextSize, Theme } from '#lib/api/types.js';
	import { ACCENTS, DENSITIES, TEXT_SIZES } from '#lib/appearance.js';
	import { Card, Segmented } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	/**
	 * Paramètres → Apparence : thème, couleur d'accent, taille du texte et densité. Chaque choix
	 * est enregistré et appliqué aussitôt à toute l'interface.
	 */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const themes: { value: Theme; label: string; icon: LucideIcon }[] = [
		{ value: 'system', label: 'Système', icon: Monitor },
		{ value: 'light', label: 'Clair', icon: Sun },
		{ value: 'dark', label: 'Sombre', icon: Moon }
	];

	const labelId = $props.id();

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

<Card title="Apparence" description="Appliquée aussitôt à toute l'application.">
	<div class="space-y-5">
		<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
			<div class="min-w-0">
				<p class="text-sm font-medium">Thème</p>
				<p class="text-[13px] text-muted">
					Système suit le mode clair ou sombre de Windows.
				</p>
			</div>
			<Segmented
				label="Thème"
				options={themes}
				value={current.theme}
				onchange={(theme: Theme) => {
					if (theme !== current.theme) void settings.update({ theme });
				}}
			/>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
			<div class="min-w-0">
				<p class="text-sm font-medium" id="{labelId}-accent">Couleur d'accent</p>
				<p class="text-[13px] text-muted">Boutons, liens, badges et contour de focus.</p>
			</div>
			<div class="flex flex-wrap gap-2" role="radiogroup" aria-labelledby="{labelId}-accent">
				{#each ACCENTS as accent, index (accent.value)}
					{@const selected = current.accent === accent.value}
					<!--
						Pastille carrée arrondie de la DA, de la couleur de la palette avec son halo :
						data-accent lui donne les couleurs de son accent (voir app.css).
					-->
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
							'flex size-8 items-center justify-center rounded-[0.625rem] bg-accent text-white ring-1 ring-black/6 transition-[box-shadow,scale] duration-150 ring-inset hover:scale-105 active:scale-95',
							selected
								? 'shadow-halo-sm outline-2 outline-offset-2 outline-accent'
								: 'shadow-xs hover:shadow-halo-sm'
						]}
					>
						{#if selected}
							<Check size={16} strokeWidth={3} aria-hidden="true" />
						{/if}
					</button>
				{/each}
			</div>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
			<div class="min-w-0">
				<p class="text-sm font-medium">Taille du texte</p>
				<p class="text-[13px] text-muted">Agrandit ou réduit toute l'interface.</p>
			</div>
			<Segmented
				label="Taille du texte"
				options={[...TEXT_SIZES]}
				value={current.textSize}
				onchange={(textSize: TextSize) => {
					if (textSize !== current.textSize) void settings.update({ textSize });
				}}
			/>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
			<div class="min-w-0">
				<p class="text-sm font-medium">Densité</p>
				<p class="text-[13px] text-muted">
					Compact resserre les marges et les listes pour en afficher davantage.
				</p>
			</div>
			<Segmented
				label="Densité"
				options={[...DENSITIES]}
				value={current.density}
				onchange={(density: Density) => {
					if (density !== current.density) void settings.update({ density });
				}}
			/>
		</div>
	</div>
</Card>
