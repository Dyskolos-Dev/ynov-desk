<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		title: string;
		description?: string;
		/** Icône Lucide, ex. `icon={BookOpen}`. */
		icon?: LucideIcon;
		/** Bouton ou lien d'action sous le texte. */
		action?: Snippet;
		class?: ClassValue;
	}

	let { title, description, icon: Icon, action, class: className }: Props = $props();
</script>

<div class={['flex flex-col items-center justify-center px-6 py-12 text-center', className]}>
	{#if Icon}
		<div
			class="mb-4 flex size-12 items-center justify-center rounded-2xl bg-primary-soft text-primary-soft-foreground"
		>
			<Icon size={24} strokeWidth={1.75} aria-hidden="true" />
		</div>
	{/if}
	<h3 class="text-[15px] font-semibold">{title}</h3>
	{#if description}
		<p class="mt-1 max-w-md text-[13px] text-muted">{description}</p>
	{/if}
	{#if action}
		<div class="mt-5">{@render action()}</div>
	{/if}
</div>
