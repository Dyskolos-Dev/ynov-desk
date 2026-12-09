<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import { portal } from '#lib/stores/portal.svelte.js';

	/**
	 * Fenêtre modale basée sur `<dialog>` : piège du focus, Échap et retour du focus
	 * à l'élément d'origine sont gérés par le navigateur. Les sites intégrés (extranet,
	 * Hyperplanning), qui passeraient par-dessus, sont masqués tant qu'elle est ouverte.
	 */
	interface Props {
		open: boolean;
		title: string;
		description?: string;
		/** Titre masqué visuellement (fenêtres de recherche, par exemple). */
		hideHeader?: boolean;
		onclose: () => void;
		children: Snippet;
		footer?: Snippet;
		class?: ClassValue;
	}

	let {
		open,
		title,
		description,
		hideHeader = false,
		onclose,
		children,
		footer,
		class: className
	}: Props = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	const id = $props.id();

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) dialog.showModal();
		else if (!open && dialog.open) dialog.close();
	});

	$effect(() => {
		if (open) return portal.cover();
	});

	function onclick(event: MouseEvent) {
		// Clic sur le fond (le <dialog> lui-même, hors de son contenu) : fermeture.
		if (event.target === dialog) onclose();
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby="{id}-title"
	aria-describedby={description ? `${id}-description` : undefined}
	onclose={() => {
		if (open) onclose();
	}}
	{onclick}
	class={[
		'm-auto w-full max-w-lg rounded-card border border-border bg-surface-raised p-0 text-foreground shadow-overlay backdrop:bg-black/45 backdrop:backdrop-blur-[2px]',
		className
	]}
>
	{#if open}
		<div class="flex max-h-[80vh] flex-col">
			<header
				class={[
					'flex items-start justify-between gap-4 px-5 pt-4',
					hideHeader && 'sr-only'
				]}
			>
				<div class="min-w-0">
					<h2 id="{id}-title" class="text-heading font-semibold">{title}</h2>
					{#if description}
						<p id="{id}-description" class="mt-0.5 text-caption text-muted">
							{description}
						</p>
					{/if}
				</div>
				<button
					type="button"
					class="-m-1 rounded-md p-1 text-muted transition-colors hover:bg-surface-hover hover:text-foreground"
					aria-label="Fermer"
					onclick={onclose}
				>
					<X size={18} aria-hidden="true" />
				</button>
			</header>
			<div class={['min-h-0 flex-1 overflow-y-auto', hideHeader ? '' : 'px-5 pt-4 pb-5']}>
				{@render children()}
			</div>
			{#if footer}
				<footer
					class="flex justify-end gap-2 rounded-b-card border-t border-border bg-surface-muted/60 px-5 py-3"
				>
					{@render footer()}
				</footer>
			{/if}
		</div>
	{/if}
</dialog>

<style>
	dialog[open] {
		animation: dialog-in 180ms cubic-bezier(0.2, 0, 0, 1);
	}

	dialog[open]::backdrop {
		animation: backdrop-in 140ms ease-out;
	}

	@keyframes dialog-in {
		from {
			opacity: 0;
			transform: translateY(6px) scale(0.98);
		}
	}

	@keyframes backdrop-in {
		from {
			opacity: 0;
		}
	}
</style>
