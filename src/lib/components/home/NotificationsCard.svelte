<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import CheckCheck from '@lucide/svelte/icons/check-check';
	import type { ClassValue } from 'svelte/elements';

	import type { MoodleNotification } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { formatRelative, parseDate } from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal } from '#lib/utils/open.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';

	interface Props {
		notifications: Resource<MoodleNotification[]>;
		now: Date;
		/** Nombre de notifications affichées. */
		limit?: number;
		class?: ClassValue;
	}

	let { notifications, now, limit = 5, class: className }: Props = $props();

	const unread = $derived((notifications.data ?? []).filter((item) => !item.read));
</script>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<div class="space-y-1.5 px-2">
				<Skeleton class="h-3.5 w-3/4" />
				<Skeleton class="h-3 w-1/2" />
			</div>
		{/each}
	</div>
{/snippet}

<Card title="Notifications" icon={Bell} iconColor="green" class={className}>
	{#snippet actions()}
		{#if unread.length > 0}
			<Badge variant="primary">
				{unread.length} non lue{unread.length > 1 ? 's' : ''}
			</Badge>
		{/if}
	{/snippet}
	<ConnectGate
		service="moodle"
		compact
		description="Vos notifications Moodle apparaîtront ici."
		loading={skeleton}
	>
		{#if notifications.data}
			{#if unread.length === 0}
				<EmptyState
					icon={CheckCheck}
					tone="success"
					title="Tout est lu"
					description="Aucune nouvelle notification : tu es à jour !"
					class="py-6"
				/>
			{:else}
				<ul class="-mx-2 space-y-1">
					{#each unread.slice(0, limit) as notification (notification.id)}
						{@const created = parseDate(notification.createdAt)}
						{@const preview = htmlToText(notification.message)}
						<li>
							<button
								type="button"
								class="flex w-full gap-3 rounded-control px-2 py-2 text-left transition-colors hover:bg-surface-hover disabled:hover:bg-transparent"
								disabled={!notification.url}
								onclick={() => void openExternal(notification.url)}
							>
								<span
									class="mt-1.5 size-2 shrink-0 rounded-full bg-primary"
									aria-hidden="true"
								></span>
								<span class="min-w-0 flex-1">
									<span class="line-clamp-2 text-[15px] font-medium">
										{notification.subject}
									</span>
									{#if preview}
										<span class="line-clamp-1 text-[13px] text-muted">
											{preview}
										</span>
									{/if}
									{#if created}
										<span class="block text-[12px] text-muted">
											{formatRelative(created, now)}
										</span>
									{/if}
								</span>
							</button>
						</li>
					{/each}
				</ul>
			{/if}
		{:else if notifications.error}
			<ErrorState
				error={notifications.error}
				service="moodle"
				compact
				retrying={notifications.loading}
				onretry={() => void notifications.load()}
			/>
		{:else}
			{@render skeleton()}
		{/if}
	</ConnectGate>
</Card>
