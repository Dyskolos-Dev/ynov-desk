<script lang="ts">
	/** Petite marche à suivre numérotée (« Où trouver ce lien ? »). */
	interface Item {
		text: string;
		/** Raccourcis clavier affichés après le texte, ex. `['Ctrl+L', 'Ctrl+C']` (« puis »). */
		keys?: string[];
	}

	interface Props {
		title: string;
		items: Item[];
	}

	let { title, items }: Props = $props();

	const id = $props.id();
</script>

<section
	class="rounded-control border border-border bg-surface-muted/70 px-4 py-3.5"
	aria-labelledby="{id}-title"
>
	<h3 id="{id}-title" class="text-label font-semibold tracking-wide text-muted uppercase">
		{title}
	</h3>
	<ol class="mt-2.5 space-y-2">
		{#each items as item, index (item.text)}
			<li class="flex items-start gap-3 text-sm">
				<span
					class="mt-px flex size-5 shrink-0 items-center justify-center rounded-full bg-primary text-[11px] font-semibold text-primary-foreground tabular-nums"
					aria-hidden="true"
				>
					{index + 1}
				</span>
				<span class="min-w-0">
					{item.text}
					{#if item.keys}
						{#each item.keys as key, keyIndex (key)}
							{#if keyIndex > 0}<span class="text-muted"> puis </span>{/if}
							<kbd
								class="rounded border border-border-strong/40 bg-surface px-1.5 py-px font-sans text-xs font-medium shadow-xs"
							>
								{key}
							</kbd>
						{/each}
					{/if}
				</span>
			</li>
		{/each}
	</ol>
</section>
