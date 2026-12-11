<script lang="ts">
	/**
	 * Interrupteur contrôlé, façon iOS : il affiche `checked` et appelle `onchange` avec la
	 * valeur demandée ; c'est au parent de mettre `checked` à jour (ex. après un enregistrement
	 * réussi).
	 */
	interface Props {
		checked: boolean;
		label: string;
		description?: string;
		disabled?: boolean;
		onchange: (checked: boolean) => void;
	}

	let { checked, label, description, disabled = false, onchange }: Props = $props();

	const id = $props.id();
</script>

<div class="flex items-center justify-between gap-6">
	<div class="min-w-0">
		<label id="{id}-label" for={id} class="text-sm font-medium">{label}</label>
		{#if description}
			<p id="{id}-description" class="text-caption text-muted">{description}</p>
		{/if}
	</div>
	<button
		{id}
		type="button"
		role="switch"
		aria-checked={checked}
		aria-labelledby="{id}-label"
		aria-describedby={description ? `${id}-description` : undefined}
		{disabled}
		onclick={() => onchange(!checked)}
		class={[
			'relative inline-flex h-6 w-10 shrink-0 items-center rounded-pill transition-colors duration-200 disabled:opacity-50',
			checked
				? 'bg-primary hover:bg-primary-hover'
				: 'bg-border-strong hover:bg-[color-mix(in_oklab,var(--border-strong),var(--foreground)_12%)]'
		]}
	>
		<span
			class={[
				'inline-block size-5 rounded-full bg-white shadow-[0_2px_4px_rgb(0_0_0/0.18),0_0_1px_rgb(0_0_0/0.12)] transition-transform duration-200 ease-[cubic-bezier(0.3,1.4,0.6,1)]',
				checked ? 'translate-x-4.5' : 'translate-x-0.5'
			]}
		></span>
	</button>
</div>
