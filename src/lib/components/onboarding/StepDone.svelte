<script lang="ts" module>
	/** Ligne du récapitulatif : ce qui a été configuré ou passé. */
	export interface SummaryItem {
		label: string;
		done: boolean;
		/** Détail (compte, thème…) ou ce qu'il reste à faire. */
		detail: string;
	}
</script>

<script lang="ts">
	/** Étape « C'est prêt ! » : récapitulatif de l'assistant. */
	import Check from '@lucide/svelte/icons/check';
	import Minus from '@lucide/svelte/icons/minus';
	import PartyPopper from '@lucide/svelte/icons/party-popper';
	import type { Attachment } from 'svelte/attachments';

	interface Props {
		items: SummaryItem[];
	}

	let { items }: Props = $props();

	const focusOnShow: Attachment<HTMLElement> = (node) => {
		node.focus({ preventScroll: true });
	};
</script>

<div class="space-y-6">
	<div class="flex flex-col items-center text-center">
		<div
			class="burst mb-5 flex size-16 items-center justify-center rounded-full bg-primary text-primary-foreground shadow-raised"
			aria-hidden="true"
		>
			<PartyPopper size={30} />
		</div>
		<h2
			tabindex="-1"
			class="font-display text-[1.75rem] leading-tight font-semibold tracking-tight outline-none"
			{@attach focusOnShow}
		>
			C'est prêt !
		</h2>
		<p class="mt-2 max-w-md text-[15px] text-muted">
			Ynov Desktop est configuré. Ce qui a été passé se règle quand vous voulez dans
			Paramètres.
		</p>
	</div>

	<ul class="divide-y divide-border rounded-card border border-border bg-surface shadow-card">
		{#each items as item, index (item.label)}
			<li class="row flex items-center gap-3 px-4 py-3" style:--delay="{120 + index * 80}ms">
				<span
					class={[
						'flex size-6 shrink-0 items-center justify-center rounded-full',
						item.done
							? 'bg-success text-white'
							: 'bg-surface-muted text-muted ring-1 ring-border'
					]}
				>
					{#if item.done}
						<Check size={14} strokeWidth={3} aria-hidden="true" />
					{:else}
						<Minus size={14} aria-hidden="true" />
					{/if}
				</span>
				<div class="min-w-0 flex-1">
					<p class="text-sm font-medium">
						{item.label}
						<span class="sr-only">: {item.done ? 'configuré' : 'passé'}</span>
					</p>
					<p class="truncate text-caption text-muted">{item.detail}</p>
				</div>
			</li>
		{/each}
	</ul>
</div>

<style>
	.burst {
		animation: burst 650ms cubic-bezier(0.34, 1.56, 0.64, 1) both;
	}

	.row {
		animation: rise 400ms cubic-bezier(0.22, 1, 0.36, 1) var(--delay) both;
	}

	@keyframes burst {
		from {
			opacity: 0;
			transform: scale(0.4) rotate(-20deg);
		}
	}

	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
	}
</style>
