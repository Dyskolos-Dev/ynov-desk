<script lang="ts">
	import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';

	import { Button } from '#lib/components/ui/index.js';

	/**
	 * Champ de lien avec un bouton « Coller » qui lit le presse-papiers. Si la lecture est refusée,
	 * le champ reçoit le focus et l'on propose Ctrl+V.
	 */
	interface Props {
		label: string;
		value: string;
		placeholder?: string;
		hint?: string;
		error?: string | null;
		/** Le lien a été collé avec le bouton, ou le champ a été quitté. */
		ontouch?: () => void;
	}

	let {
		label,
		value = $bindable(''),
		placeholder,
		hint,
		error = null,
		ontouch
	}: Props = $props();

	const id = $props.id();

	let input: HTMLInputElement | undefined = $state();
	let pasteRefused = $state(false);

	async function paste() {
		pasteRefused = false;
		try {
			const text = (await navigator.clipboard.readText()).trim();
			if (text) {
				value = text;
				ontouch?.();
			} else {
				pasteRefused = true;
			}
		} catch {
			pasteRefused = true;
		}
		input?.focus();
	}

	const help = $derived(
		error ??
			(pasteRefused
				? 'Presse-papiers vide ou inaccessible : cliquez dans le champ puis Ctrl+V.'
				: (hint ?? null))
	);
</script>

<div class="space-y-1.5">
	<label for={id} class="block text-sm font-medium">{label}</label>
	<div class="flex gap-2">
		<input
			{id}
			bind:this={input}
			bind:value
			type="url"
			inputmode="url"
			spellcheck={false}
			autocomplete="off"
			{placeholder}
			aria-invalid={error ? true : undefined}
			aria-describedby={help ? `${id}-help` : undefined}
			onblur={() => {
				if (value.trim()) ontouch?.();
			}}
			class={[
				// Mêmes bordure, rayon et anneau que le TextField du kit.
				'h-10 min-w-0 flex-1 rounded-control border bg-surface px-3.5 text-sm transition-[border-color,box-shadow] duration-150 outline-none placeholder:text-muted focus-visible:ring-4 focus-visible:outline-none',
				error
					? 'border-danger focus-visible:ring-danger/15'
					: 'border-border-strong hover:border-muted/60 focus-visible:border-ring focus-visible:ring-ring/20'
			]}
		/>
		<Button variant="secondary" class="h-10" onclick={() => void paste()}>
			<ClipboardPaste size={16} aria-hidden="true" />
			Coller
		</Button>
	</div>
	{#if help}
		<p
			id="{id}-help"
			class={['text-caption', error ? 'text-danger' : 'text-muted']}
			role={error ? 'alert' : undefined}
		>
			{help}
		</p>
	{/if}
</div>
