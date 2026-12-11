<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { ClassValue } from 'svelte/elements';

	import type { ChipColor } from './chip.js';

	/**
	 * Pastille d'icône carrée arrondie de la DA : `solid` (fond de la couleur, icône blanche,
	 * comme les rubriques de la barre latérale) ou `soft` (fond teinté à 12 %, icône de la
	 * couleur, comme les cartes de fonctionnalités). Décorative : le texte voisin porte le sens.
	 */
	interface Props {
		icon: LucideIcon;
		color?: ChipColor;
		variant?: 'solid' | 'soft';
		/** sm 24 px (listes, barre latérale), md 32 px (titres de carte), lg 48 px, xl 56 px. */
		size?: 'sm' | 'md' | 'lg' | 'xl';
		/** Halo coloré doux dessous (élément mis en avant). */
		halo?: boolean;
		class?: ClassValue;
	}

	let {
		icon: Icon,
		color = 'accent',
		variant = 'soft',
		size = 'md',
		halo = false,
		class: className
	}: Props = $props();

	// Classes écrites en entier : Tailwind ne les génère que s'il les trouve dans le code.
	const colors: Record<ChipColor, { solid: string; soft: string; halo: string }> = {
		accent: {
			solid: 'bg-accent text-white',
			soft: 'bg-primary-soft text-primary-soft-foreground',
			halo: 'shadow-halo'
		},
		green: {
			solid: 'bg-brand-green text-white',
			soft: 'bg-brand-green/12 text-brand-green',
			halo: 'shadow-halo-green'
		},
		turquoise: {
			solid: 'bg-brand-turquoise text-white',
			soft: 'bg-brand-turquoise/12 text-brand-turquoise',
			halo: 'shadow-halo-turquoise'
		},
		blue: {
			solid: 'bg-brand-blue text-white',
			soft: 'bg-brand-blue/12 text-brand-blue',
			halo: 'shadow-halo-blue'
		},
		indigo: {
			solid: 'bg-brand-indigo text-white',
			soft: 'bg-brand-indigo/12 text-brand-indigo',
			halo: 'shadow-halo-indigo'
		},
		violet: {
			solid: 'bg-brand-violet text-white',
			soft: 'bg-brand-violet/12 text-brand-violet',
			halo: 'shadow-halo-violet'
		},
		rose: {
			solid: 'bg-brand-rose text-white',
			soft: 'bg-brand-rose/12 text-brand-rose',
			halo: 'shadow-halo-rose'
		},
		orange: {
			solid: 'bg-brand-orange text-white',
			soft: 'bg-brand-orange/12 text-brand-orange',
			halo: 'shadow-halo-orange'
		},
		gray: {
			solid: 'bg-brand-gray text-white',
			soft: 'bg-surface-hover text-muted',
			halo: 'shadow-card'
		}
	};

	const sizes = {
		sm: { chip: 'size-6 rounded-chip', icon: 14 },
		md: { chip: 'size-8 rounded-[0.625rem]', icon: 16 },
		lg: { chip: 'size-12 rounded-[0.875rem]', icon: 22 },
		xl: { chip: 'size-14 rounded-card', icon: 26 }
	} as const;
</script>

<span
	class={[
		'inline-flex shrink-0 items-center justify-center',
		sizes[size].chip,
		colors[color][variant],
		halo && colors[color].halo,
		className
	]}
	aria-hidden="true"
>
	<Icon size={sizes[size].icon} strokeWidth={size === 'sm' ? 2.25 : 2} />
</span>
