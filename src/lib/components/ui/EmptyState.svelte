<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	type Tone = 'primary' | 'neutral' | 'success' | 'warning' | 'danger';

	interface Props {
		title: string;
		description?: string;
		/** Icône Lucide, ex. `icon={BookOpen}`. */
		icon?: LucideIcon;
		/** Couleur de la pastille de l'icône (accent par défaut). */
		tone?: Tone;
		/** Bouton ou lien d'action sous le texte. */
		action?: Snippet;
		class?: ClassValue;
	}

	let {
		title,
		description,
		icon: Icon,
		tone = 'primary',
		action,
		class: className
	}: Props = $props();

	// Pastille de la DA : carré arrondi au fond doux de la couleur, icône de la couleur.
	const tones: Record<Tone, string> = {
		primary: 'bg-primary-soft text-primary-soft-foreground',
		neutral: 'bg-surface-hover text-muted',
		success: 'bg-success-soft text-success-soft-foreground',
		warning: 'bg-warning-soft text-warning-soft-foreground',
		danger: 'bg-danger-soft text-danger-soft-foreground'
	};
</script>

<div class={['flex flex-col items-center justify-center px-6 py-12 text-center', className]}>
	{#if Icon}
		<div
			class={['mb-5 flex size-14 items-center justify-center rounded-card', tones[tone]]}
			aria-hidden="true"
		>
			<Icon size={26} strokeWidth={1.75} />
		</div>
	{/if}
	<h3 class="font-display text-lg font-semibold tracking-tight">{title}</h3>
	{#if description}
		<p class="mt-1.5 max-w-md text-sm text-pretty text-muted">{description}</p>
	{/if}
	{#if action}
		<div class="mt-5">{@render action()}</div>
	{/if}
</div>
