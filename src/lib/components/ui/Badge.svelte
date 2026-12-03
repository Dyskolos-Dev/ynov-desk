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
		neutral: { badge: 'bg-surface-muted text-muted', dot: 'bg-muted' },
		primary: { badge: 'bg-primary-soft text-primary-soft-foreground', dot: 'bg-primary' },
		success: { badge: 'bg-success-soft text-success-soft-foreground', dot: 'bg-success' },
		warning: { badge: 'bg-warning-soft text-warning-soft-foreground', dot: 'bg-warning' },
		danger: { badge: 'bg-danger-soft text-danger-soft-foreground', dot: 'bg-danger' },
		info: { badge: 'bg-info-soft text-info-soft-foreground', dot: 'bg-info' }
	};
</script>

<span
	class={[
		'inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap',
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
