<script lang="ts" generics="T extends string">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import type { HTMLSelectAttributes } from 'svelte/elements';

	interface Option {
		value: T;
		label: string;
		disabled?: boolean;
	}

	/** Liste déroulante native, à l'allure des champs de la DA (même hauteur et même trait). */
	interface Props extends Omit<HTMLSelectAttributes, 'value'> {
		label: string;
		/** Libellé lu par les lecteurs d'écran seulement (le contexte suffit à l'œil). */
		hideLabel?: boolean;
		value?: T;
		options: Option[];
		/** Aide affichée sous le champ. */
		hint?: string;
	}

	let {
		label,
		hideLabel = false,
		value = $bindable(),
		options,
		hint,
		class: className,
		...rest
	}: Props = $props();

	const id = $props.id();
</script>

<div class={['space-y-1.5', className]}>
	<label for={id} class={hideLabel ? 'sr-only' : 'block text-sm font-medium'}>{label}</label>
	<div class="relative">
		<select
			{id}
			bind:value
			aria-describedby={hint ? `${id}-help` : undefined}
			class="h-10 w-full cursor-pointer appearance-none rounded-control border border-border-strong bg-surface pr-10 pl-3.5 text-sm transition-[border-color,box-shadow] duration-150 outline-none hover:border-muted/60 focus-visible:border-ring focus-visible:ring-4 focus-visible:ring-ring/20 focus-visible:outline-none disabled:cursor-default disabled:opacity-50"
			{...rest}
		>
			{#each options as option (option.value)}
				<option value={option.value} disabled={option.disabled}>{option.label}</option>
			{/each}
		</select>
		<ChevronDown
			size={16}
			class="pointer-events-none absolute top-1/2 right-3.5 -translate-y-1/2 text-muted"
			aria-hidden="true"
		/>
	</div>
	{#if hint}
		<p id="{id}-help" class="text-caption text-muted">{hint}</p>
	{/if}
</div>
