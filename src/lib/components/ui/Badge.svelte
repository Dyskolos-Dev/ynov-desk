<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	type Variant = 'neutral' | 'primary' | 'success' | 'warning' | 'danger' | 'info';

	interface Props extends HTMLAttributes<HTMLSpanElement> {
		variant?: Variant;
		/** Affiche une pastille de couleur avant le texte. */
		dot?: boolean;
		children: Snippet;
	}

	let { variant = 'neutral', dot = false, class: className, children, ...rest }: Props = $props();

	const variants: Record<Variant, { badge: string; dot: string }> = {
		neutral: { badge: 'bg-surface-muted text-muted ring-border', dot: 'bg-muted' },
		primary: {
			badge: 'bg-primary-soft text-primary-soft-foreground ring-primary/15',
			dot: 'bg-primary'
		},
		success: {
			badge: 'bg-success-soft text-success-soft-foreground ring-success/20',
			dot: 'bg-success'
		},
		warning: {
			badge: 'bg-warning-soft text-warning-soft-foreground ring-warning/25',
			dot: 'bg-warning'
		},
		danger: {
			badge: 'bg-danger-soft text-danger-soft-foreground ring-danger/15',
			dot: 'bg-danger'
		},
		info: { badge: 'bg-info-soft text-info-soft-foreground ring-info/20', dot: 'bg-info' }
	};
</script>

<span
	class={[
		'inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap tabular-nums ring-1 ring-inset',
		variants[variant].badge,
		className
	]}
	{...rest}
>
	{#if dot}
		<span class={['size-1.5 rounded-full', variants[variant].dot]} aria-hidden="true"></span>
	{/if}
	{@render children()}
</span>
