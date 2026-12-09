<script lang="ts">
	/**
	 * Interrupteur contrôlé : il affiche `checked` et appelle `onchange` avec la valeur
	 * demandée ; c'est au parent de mettre `checked` à jour (ex. après un enregistrement réussi).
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
			'relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-150 disabled:opacity-50',
			checked ? 'bg-primary hover:bg-primary-hover' : 'bg-border-strong hover:bg-muted'
		]}
	>
		<span
			class={[
				'inline-block size-4 rounded-full bg-white shadow-xs transition-transform duration-200 ease-out',
				checked ? 'translate-x-4.5' : 'translate-x-0.5'
			]}
		></span>
	</button>
</div>
