<script lang="ts" generics="T extends string">
	import type { LucideIcon } from '@lucide/svelte';
	import type { ClassValue } from 'svelte/elements';

	interface Option {
		value: T;
		label: string;
		icon?: LucideIcon;
		/** Compteur affiché après le libellé. */
		count?: number | null;
	}

	/**
	 * Contrôle segmenté en pilule, comme sur iOS : une piste teintée, l'option choisie en pastille
	 * blanche (plus claire en sombre) avec une ombre légère.
	 */
	interface Props {
		options: Option[];
		value: T;
		label: string;
		onchange: (value: T) => void;
		/**
		 * `tabs` : onglets qui contrôlent un panneau (`aria-controls` = `panelId`) ;
		 * `radio` : simple choix exclusif.
		 */
		mode?: 'tabs' | 'radio';
		panelId?: string;
		class?: ClassValue;
	}

	let {
		options,
		value,
		label,
		onchange,
		mode = 'radio',
		panelId,
		class: className
	}: Props = $props();

	let buttons: HTMLButtonElement[] = $state([]);

	/** Flèches gauche/droite, Début/Fin : navigation au clavier entre les options. */
	function onkeydown(event: KeyboardEvent, index: number) {
		let next: number | null = null;
		if (event.key === 'ArrowRight') next = (index + 1) % options.length;
		else if (event.key === 'ArrowLeft') next = (index - 1 + options.length) % options.length;
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = options.length - 1;
		if (next === null) return;
		event.preventDefault();
		const option = options[next];
		if (!option) return;
		onchange(option.value);
		buttons[next]?.focus();
	}
</script>

<div
	class={[
		'inline-flex gap-0.5 rounded-pill bg-surface-hover p-0.5 dark:bg-surface-muted',
		className
	]}
	role={mode === 'tabs' ? 'tablist' : 'radiogroup'}
	aria-label={label}
>
	{#each options as option, index (option.value)}
		{@const selected = option.value === value}
		<button
			bind:this={buttons[index]}
			type="button"
			role={mode === 'tabs' ? 'tab' : 'radio'}
			aria-selected={mode === 'tabs' ? selected : undefined}
			aria-checked={mode === 'radio' ? selected : undefined}
			aria-controls={mode === 'tabs' ? panelId : undefined}
			tabindex={selected ? 0 : -1}
			onclick={() => onchange(option.value)}
			onkeydown={(event) => onkeydown(event, index)}
			class={[
				'flex items-center gap-2 rounded-pill px-3.5 py-1.5 text-caption font-medium transition-[background-color,color,box-shadow] duration-150',
				selected
					? 'bg-surface text-foreground shadow-[0_1px_3px_rgb(0_0_0/0.12)] dark:bg-surface-hover'
					: 'text-foreground/70 hover:text-foreground'
			]}
		>
			{#if option.icon}
				<option.icon size={15} aria-hidden="true" />
			{/if}
			{option.label}
			{#if option.count !== undefined && option.count !== null}
				<span
					class={[
						'min-w-5 rounded-pill px-1.5 text-center text-label font-semibold tabular-nums',
						selected
							? 'bg-primary-soft text-primary-soft-foreground'
							: 'bg-foreground/8 text-foreground/70'
					]}
				>
					{option.count}
				</span>
			{/if}
		</button>
	{/each}
</div>
