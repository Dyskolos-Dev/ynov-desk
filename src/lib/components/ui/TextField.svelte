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
			'h-9 w-full rounded-control border bg-surface px-3 text-sm shadow-card transition-colors outline-none placeholder:text-muted focus-visible:outline-2 focus-visible:outline-offset-0',
			error
				? 'border-danger focus-visible:outline-danger'
				: 'border-border focus-visible:outline-ring'
		]}
		{...rest}
	/>
	{#if error}
		<p id="{id}-help" class="text-[13px] text-danger">{error}</p>
	{:else if hint}
		<p id="{id}-help" class="text-[13px] text-muted">{hint}</p>
	{/if}
</div>
