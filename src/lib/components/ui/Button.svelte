<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	import Spinner from './Spinner.svelte';

	/**
	 * Bouton en pilule de la DA. `primary` : couleur d'accent avec un halo doux (bleu #0071E3
	 * par défaut) ; `secondary` : fond de carte et trait ; `ghost` : sans fond ; `danger` :
	 * action destructrice.
	 */
	type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
	/**
	 * `sm` 32 px, `md` 36 px, `lg` 44 px (action principale d'un écran, comme la DA) ;
	 * `icon` : bouton rond de la hauteur de `sm`, pour une icône seule (donner un aria-label).
	 */
	type Size = 'sm' | 'md' | 'lg' | 'icon';

	interface Props extends HTMLButtonAttributes {
		variant?: Variant;
		size?: Size;
		/** Affiche un indicateur de chargement et désactive le bouton. */
		loading?: boolean;
		children: Snippet;
	}

	let {
		variant = 'primary',
		size = 'md',
		loading = false,
		disabled = false,
		type = 'button',
		class: className,
		children,
		...rest
	}: Props = $props();

	const variants: Record<Variant, string> = {
		primary: 'bg-primary text-primary-foreground shadow-halo-sm hover:bg-primary-hover',
		secondary:
			'border border-border-strong bg-surface text-foreground shadow-xs hover:bg-surface-hover',
		ghost: 'text-foreground hover:bg-surface-hover',
		danger: 'bg-danger text-danger-foreground shadow-xs hover:bg-danger-hover'
	};

	const sizes: Record<Size, string> = {
		sm: 'h-8 gap-1.5 px-3.5 text-caption font-medium',
		md: 'h-9 gap-2 px-4.5 text-sm font-medium',
		lg: 'h-11 gap-2 px-6 text-[15px] font-semibold',
		icon: 'size-8 text-caption'
	};
</script>

<button
	{type}
	disabled={disabled || loading}
	aria-busy={loading}
	class={[
		'inline-flex shrink-0 items-center justify-center rounded-pill whitespace-nowrap transition-[background-color,border-color,color,box-shadow,scale] duration-150 select-none active:scale-[0.97] disabled:pointer-events-none disabled:opacity-50 disabled:shadow-none',
		variants[variant],
		sizes[size],
		className
	]}
	{...rest}
>
	{#if loading}
		<Spinner size="sm" />
	{/if}
	{@render children()}
</button>
