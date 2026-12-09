<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import Info from '@lucide/svelte/icons/info';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import X from '@lucide/svelte/icons/x';
	import { flip } from 'svelte/animate';
	import { fly } from 'svelte/transition';

	import { portal } from '#lib/stores/portal.svelte.js';
	import { toast, type ToastVariant } from '#lib/stores/toast.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	const icons: Record<ToastVariant, { icon: LucideIcon; class: string }> = {
		info: { icon: Info, class: 'text-info' },
		success: { icon: CircleCheck, class: 'text-success' },
		warning: { icon: TriangleAlert, class: 'text-warning' },
		error: { icon: CircleAlert, class: 'text-danger' }
	};
</script>

<!--
	Deux régions : les erreurs sont annoncées immédiatement, le reste poliment.
	Un site intégré (webview) passerait par-dessus : tant qu'il est à l'écran, les notifications
	se rangent au-dessus de la barre latérale (w-60), hors de sa zone.
-->
<div
	class={[
		'pointer-events-none fixed bottom-4 z-50 flex flex-col gap-2',
		portal.mounted ? 'left-3 w-54' : 'right-4 w-full max-w-sm'
	]}
	aria-label="Notifications"
>
	{#each toast.items as item (item.id)}
		{@const Icon = icons[item.variant].icon}
		<div
			role={item.variant === 'error' ? 'alert' : 'status'}
			aria-live={item.variant === 'error' ? 'assertive' : 'polite'}
			class="pointer-events-auto flex items-start gap-3 rounded-card border border-border bg-surface-raised p-3.5 shadow-overlay"
			animate:flip={{ duration: motion(160) }}
			in:fly={{ y: 12, duration: motion(180) }}
			out:fly={{ x: 24, duration: motion(140) }}
			onmouseenter={() => toast.pause(item.id)}
			onmouseleave={() => toast.resume(item.id)}
			onfocusin={() => toast.pause(item.id)}
			onfocusout={() => toast.resume(item.id)}
		>
			<Icon
				size={18}
				class={['mt-0.5 shrink-0', icons[item.variant].class]}
				aria-hidden="true"
			/>
			<div class="min-w-0 flex-1">
				<p class="text-sm font-medium">{item.title}</p>
				{#if item.message}
					<p class="mt-0.5 text-caption break-words text-muted">{item.message}</p>
				{/if}
				{#if item.action}
					{@const action = item.action}
					<button
						type="button"
						class="mt-2 text-caption font-medium text-primary hover:underline"
						onclick={() => {
							action.run();
							toast.dismiss(item.id);
						}}
					>
						{action.label}
					</button>
				{/if}
			</div>
			<button
				type="button"
				class="-m-1 rounded-md p-1 text-muted transition-colors hover:bg-surface-hover hover:text-foreground"
				aria-label="Fermer la notification"
				onclick={() => toast.dismiss(item.id)}
			>
				<X size={16} aria-hidden="true" />
			</button>
		</div>
	{/each}
</div>
