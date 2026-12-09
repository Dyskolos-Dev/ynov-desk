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

	// Pastille : fond doux de la couleur, halo plus clair autour.
	const tones: Record<Tone, string> = {
		primary: 'bg-primary-soft text-primary-soft-foreground ring-primary-soft/50',
		neutral: 'bg-surface-muted text-muted ring-surface-muted/60',
		success: 'bg-success-soft text-success-soft-foreground ring-success-soft/50',
		warning: 'bg-warning-soft text-warning-soft-foreground ring-warning-soft/50',
		danger: 'bg-danger-soft text-danger-soft-foreground ring-danger-soft/50'
	};
</script>

<div class={['flex flex-col items-center justify-center px-6 py-12 text-center', className]}>
	{#if Icon}
		<div
			class={[
				'mb-5 flex size-12 items-center justify-center rounded-2xl ring-8',
				tones[tone]
			]}
			aria-hidden="true"
		>
			<Icon size={22} strokeWidth={1.75} />
		</div>
	{/if}
	<h3 class="text-heading font-semibold">{title}</h3>
	{#if description}
		<p class="mt-1.5 max-w-md text-caption text-pretty text-muted">{description}</p>
	{/if}
	{#if action}
		<div class="mt-5">{@render action()}</div>
	{/if}
</div>
