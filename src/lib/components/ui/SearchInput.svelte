<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'value' | 'type'> {
		value?: string;
		/** Libellé lu par les lecteurs d'écran (le champ n'a pas de libellé visible). */
		label: string;
		input?: HTMLInputElement;
	}

	let {
		value = $bindable(''),
		label,
		input = $bindable(),
		class: className,
		...rest
	}: Props = $props();
</script>

<div class={['relative', className]}>
	<Search
		size={16}
		class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted"
		aria-hidden="true"
	/>
	<input
		bind:this={input}
		bind:value
		type="search"
		aria-label={label}
		autocomplete="off"
		spellcheck={false}
		class="h-9 w-full rounded-control border border-border-strong/70 bg-surface pr-8 pl-9 text-sm shadow-xs transition-[border-color,box-shadow] duration-150 outline-none placeholder:text-muted hover:border-border-strong focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
		{...rest}
	/>
	{#if value}
		<button
			type="button"
			class="absolute top-1/2 right-1.5 -translate-y-1/2 rounded-md p-1 text-muted transition-colors hover:bg-surface-hover hover:text-foreground"
			aria-label="Effacer la recherche"
			onclick={() => {
				value = '';
				input?.focus();
			}}
		>
			<X size={14} aria-hidden="true" />
		</button>
	{/if}
</div>
