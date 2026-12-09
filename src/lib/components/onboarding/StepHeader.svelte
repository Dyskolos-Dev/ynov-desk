<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Attachment } from 'svelte/attachments';

	/**
	 * Titre d'une étape de l'assistant. Le titre reçoit le focus à l'affichage de l'étape : un
	 * lecteur d'écran l'annonce, et Tab mène ensuite au premier champ.
	 */
	interface Props {
		icon: LucideIcon;
		title: string;
		description: string;
		/** Étape facultative : petite mention à côté de l'icône. */
		optional?: boolean;
	}

	let { icon: Icon, title, description, optional = false }: Props = $props();

	const focusOnShow: Attachment<HTMLElement> = (node) => {
		node.focus({ preventScroll: true });
	};
</script>

<header class="space-y-3">
	<div class="flex items-center gap-3">
		<div
			class="flex size-11 items-center justify-center rounded-xl bg-primary-soft text-primary-soft-foreground shadow-xs"
			aria-hidden="true"
		>
			<Icon size={22} />
		</div>
		{#if optional}
			<span
				class="rounded-full border border-border px-2 py-0.5 text-label font-medium text-muted"
			>
				Facultatif
			</span>
		{/if}
	</div>
	<h2
		tabindex="-1"
		class="font-display text-title font-semibold outline-none"
		{@attach focusOnShow}
	>
		{title}
	</h2>
	<p class="text-[15px] leading-relaxed text-muted">{description}</p>
</header>
