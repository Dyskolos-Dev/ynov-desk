<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	import Spinner from './Spinner.svelte';

	type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
	type Size = 'sm' | 'md';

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
		primary: 'bg-primary text-primary-foreground shadow-card hover:bg-primary-hover',
		secondary:
			'border border-border bg-surface text-foreground shadow-card hover:bg-surface-hover',
		ghost: 'text-foreground hover:bg-surface-hover',
		danger: 'bg-danger text-white shadow-card hover:bg-danger-hover'
	};

	const sizes: Record<Size, string> = {
		sm: 'h-8 gap-1.5 px-3 text-[13px]',
		md: 'h-9 gap-2 px-4 text-sm'
	};
</script>

<button
	{type}
	disabled={disabled || loading}
	aria-busy={loading}
	class={[
		'inline-flex shrink-0 items-center justify-center rounded-control font-medium whitespace-nowrap transition-colors select-none disabled:pointer-events-none disabled:opacity-50',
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
