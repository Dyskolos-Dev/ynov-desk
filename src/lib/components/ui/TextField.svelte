<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'value'> {
		label: string;
		value?: string;
		/** Aide affichée sous le champ. */
		hint?: string;
		/** Message d'erreur : remplace l'aide et met le champ en évidence. */
		error?: string | null;
	}

	let {
		label,
		value = $bindable(''),
		hint,
		error = null,
		type = 'text',
		class: className,
		...rest
	}: Props = $props();

	const id = $props.id();
</script>

<div class={['space-y-1.5', className]}>
	<label for={id} class="block text-sm font-medium">{label}</label>
	<input
		{id}
		{type}
		bind:value
		aria-invalid={error ? true : undefined}
		aria-describedby={error || hint ? `${id}-help` : undefined}
		class={[
			'h-9 w-full rounded-control border bg-surface px-3 text-sm shadow-xs transition-[border-color,box-shadow] duration-150 outline-none placeholder:text-muted focus-visible:ring-3 focus-visible:outline-none',
			error
				? 'border-danger focus-visible:ring-danger/20'
				: 'border-border-strong/70 hover:border-border-strong focus-visible:border-ring focus-visible:ring-ring/25'
		]}
		{...rest}
	/>
	{#if error}
		<p id="{id}-help" class="text-caption text-danger">{error}</p>
	{:else if hint}
		<p id="{id}-help" class="text-caption text-muted">{hint}</p>
	{/if}
</div>
