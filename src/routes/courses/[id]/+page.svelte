<script lang="ts">
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import FolderSync from '@lucide/svelte/icons/folder-sync';
	import Inbox from '@lucide/svelte/icons/inbox';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import { resolve } from '$app/paths';
	import { getCourseContents } from '#lib/api/index.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import ModuleItem from '#lib/components/courses/ModuleItem.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import {
		Badge,
		Button,
		Card,
		EmptyState,
		ErrorState,
		ProgressBar,
		Skeleton
	} from '#lib/components/ui/index.js';
	import { courses } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { sync } from '#lib/stores/sync.svelte.js';
	import { plural } from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal } from '#lib/utils/open.js';
	import { Resource } from '#lib/utils/resource.svelte.js';

	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const courseId = $derived(Number(params.id));
	const contents = $derived(
		new Resource(
			'get_course_contents',
			() => getCourseContents(courseId),
			() => void session.refresh()
		)
	);

	$effect(() => {
		const resource = contents;
		if (!session.moodleConnected) return;
		untrack(() => {
			void resource.load();
			void courses.ensure();
		});
	});

	const course = $derived(courses.data?.find((item) => item.id === courseId) ?? null);
	const title = $derived(course?.fullName ?? 'Cours');

	const sections = $derived(
		(contents.data ?? []).filter(
			(section) => section.modules.length > 0 || htmlToText(section.summary) !== ''
		)
	);
	const fileStats = $derived.by(() => {
		let total = 0;
		let local = 0;
		for (const section of contents.data ?? []) {
			for (const module of section.modules) {
				for (const file of module.files) {
					total += 1;
					if (file.localPath) local += 1;
				}
			}
		}
		return { total, local };
	});

	const courseSync = $derived(sync.byCourse[courseId] ?? null);
	const syncing = $derived(courseSync?.status.state === 'running');
	const syncPercent = $derived(
		courseSync && courseSync.status.itemsTotal > 0
			? (courseSync.status.itemsDone / courseSync.status.itemsTotal) * 100
			: null
	);

	async function synchronize() {
		const ok = await sync.run(courseId, title);
		// Les chemins locaux des fichiers ont changé.
		if (ok) void contents.load();
	}
</script>

<a
	href={resolve('/courses')}
	class="group mb-3 inline-flex items-center gap-1.5 rounded-md text-caption font-medium text-muted transition-colors hover:text-foreground"
>
	<ArrowLeft
		size={14}
		class="transition-transform group-hover:-translate-x-0.5"
		aria-hidden="true"
	/>
	Tous les cours
</a>

<PageHeader {title} description={course?.categoryName ?? course?.shortName ?? undefined}>
	{#snippet actions()}
		{#if session.moodleConnected}
			<Button
				variant="ghost"
				size="icon"
				loading={contents.loading && contents.data !== null}
				onclick={() => void contents.load()}
				aria-label="Actualiser le contenu du cours"
				title="Actualiser"
			>
				{#if !(contents.loading && contents.data !== null)}<RefreshCw
						size={14}
						aria-hidden="true"
					/>{/if}
			</Button>
			{#if course}
				{@const url = course.viewUrl}
				<Button variant="secondary" size="sm" onclick={() => void openExternal(url)}>
					<ExternalLink size={14} aria-hidden="true" />
					Ouvrir dans Moodle
				</Button>
			{/if}
			<Button
				size="sm"
				loading={syncing}
				disabled={contents.data === null}
				onclick={synchronize}
			>
				{#if !syncing}<FolderSync size={14} aria-hidden="true" />{/if}
				Synchroniser les fichiers
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<Card>
				<Skeleton class="mb-5 h-5 w-48" />
				<div class="space-y-3">
					{#each { length: 3 }, row (row)}
						<div class="flex items-center gap-3">
							<Skeleton class="size-8 rounded-lg" />
							<div class="flex-1 space-y-1.5">
								<Skeleton class="h-3.5 w-2/3" />
								<Skeleton class="h-3 w-1/3" />
							</div>
						</div>
					{/each}
				</div>
			</Card>
		{/each}
	</div>
{/snippet}

<ConnectGate
	service="moodle"
	description="Connectez-vous pour voir les sections, les activités et les fichiers de ce cours."
	loading={skeleton}
>
	{#if courseSync && (syncing || courseSync.status.state === 'error')}
		<div
			class="mb-5 rounded-card border border-border bg-surface p-4 shadow-card"
			role="status"
			aria-live="polite"
		>
			<div class="mb-2.5 flex items-center justify-between gap-4 text-sm">
				<p class="min-w-0 truncate">
					{#if syncing}
						<span class="font-medium">Synchronisation des fichiers…</span>
						{#if courseSync.currentFile}
							<span class="text-muted"> {courseSync.currentFile}</span>
						{/if}
					{:else}
						<span class="font-medium text-danger">Synchronisation incomplète.</span>
						<span class="text-muted"> {courseSync.status.message ?? ''}</span>
					{/if}
				</p>
				{#if courseSync.status.itemsTotal > 0}
					<span class="shrink-0 text-caption font-medium text-muted tabular-nums">
						{courseSync.status.itemsDone} / {courseSync.status.itemsTotal}
					</span>
				{/if}
			</div>
			{#if syncing}
				<ProgressBar value={syncPercent} label="Synchronisation des fichiers du cours" />
			{/if}
		</div>
	{/if}

	{#if contents.data}
		{#if fileStats.total > 0}
			<p class="mb-4 flex items-center gap-2 text-caption text-muted tabular-nums">
				{plural(fileStats.total, 'fichier')}
				<Badge variant={fileStats.local === fileStats.total ? 'success' : 'neutral'}>
					{fileStats.local === fileStats.total
						? 'Tous sur cet ordinateur'
						: `${fileStats.local} sur cet ordinateur`}
				</Badge>
			</p>
		{/if}

		{#if sections.length === 0}
			<Card>
				<EmptyState
					icon={Inbox}
					title="Ce cours est vide"
					description="Aucune section ni activité n'est visible pour le moment."
				/>
			</Card>
		{:else}
			<div class="space-y-4">
				{#each sections as section (section.id)}
					{@const summary = htmlToText(section.summary)}
					<details
						class="group overflow-hidden rounded-card border border-border bg-surface shadow-card"
						open
					>
						<summary
							class="flex cursor-pointer list-none items-center gap-3 px-5 py-3.5 transition-colors select-none hover:bg-surface-muted/70 [&::-webkit-details-marker]:hidden"
						>
							<span
								class="flex size-6 shrink-0 items-center justify-center rounded-md bg-surface-muted text-muted"
								aria-hidden="true"
							>
								<ChevronRight
									size={15}
									class="transition-transform duration-200 group-open:rotate-90"
								/>
							</span>
							<h2 class="min-w-0 flex-1 text-heading font-semibold">
								{section.name ||
									(section.number === 0
										? 'Généralités'
										: `Section ${section.number}`)}
							</h2>
							{#if !section.visible}<Badge>Masquée</Badge>{/if}
							<span
								class="shrink-0 rounded-full bg-surface-muted px-2 py-0.5 text-xs font-medium text-muted tabular-nums"
							>
								{plural(section.modules.length, 'activité')}
							</span>
						</summary>
						{#if summary}
							<p
								class="border-t border-border bg-surface-muted/40 px-5 py-3 text-caption whitespace-pre-line text-muted"
								data-selectable
							>
								{summary}
							</p>
						{/if}
						{#if section.modules.length > 0}
							<ul class="divide-y divide-border border-t border-border">
								{#each section.modules as module (module.id)}
									<ModuleItem {courseId} {module} />
								{/each}
							</ul>
						{/if}
					</details>
				{/each}
			</div>
		{/if}
	{:else if contents.error}
		<Card>
			<ErrorState
				error={contents.error}
				service="moodle"
				retrying={contents.loading}
				onretry={() => void contents.load()}
			/>
		</Card>
	{:else}
		{@render skeleton()}
	{/if}
</ConnectGate>
