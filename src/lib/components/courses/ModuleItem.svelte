<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Check from '@lucide/svelte/icons/check';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import Download from '@lucide/svelte/icons/download';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import File from '@lucide/svelte/icons/file';
	import FileText from '@lucide/svelte/icons/file-text';
	import Folder from '@lucide/svelte/icons/folder';
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import Link from '@lucide/svelte/icons/link';
	import MessagesSquare from '@lucide/svelte/icons/messages-square';
	import Puzzle from '@lucide/svelte/icons/puzzle';
	import SquareCheckBig from '@lucide/svelte/icons/square-check-big';

	import { downloadFile } from '#lib/api/index.js';
	import type { CourseModule, MoodleFile } from '#lib/api/types.js';
	import { Spinner } from '#lib/components/ui/index.js';
	import { toast } from '#lib/stores/toast.svelte.js';
	import { formatShortDate, formatSize, parseDate } from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal, openLocalFile, revealLocalFile } from '#lib/utils/open.js';

	interface Props {
		courseId: number;
		module: CourseModule;
	}

	let { courseId, module }: Props = $props();

	const icons: Record<string, LucideIcon> = {
		resource: FileText,
		folder: Folder,
		url: Link,
		assign: ClipboardList,
		forum: MessagesSquare,
		quiz: SquareCheckBig,
		page: FileText
	};
	const Icon = $derived(icons[module.modName] ?? Puzzle);
	const description = $derived(htmlToText(module.description));

	/** Téléchargements en cours et chemins obtenus pendant cette visite (clé : filePath+fileName). */
	let downloading = $state<Record<string, boolean>>({});
	let downloaded = $state<Record<string, string>>({});

	const fileKey = (file: MoodleFile) => `${file.filePath}${file.fileName}`;

	async function download(file: MoodleFile) {
		const key = fileKey(file);
		downloading[key] = true;
		try {
			const path = await downloadFile(courseId, file);
			downloaded[key] = path;
			toast.success('Fichier téléchargé', {
				message: file.fileName,
				action: { label: 'Ouvrir', run: () => void openLocalFile(path) }
			});
		} catch (error) {
			toast.error(`Téléchargement de « ${file.fileName} » impossible`, error, 'moodle');
		} finally {
			delete downloading[key];
		}
	}
</script>

<li class="px-5 py-3.5">
	<div class="flex items-start gap-3">
		<div
			class="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-surface-muted text-muted"
			aria-hidden="true"
		>
			<Icon size={16} />
		</div>
		<div class="min-w-0 flex-1">
			<div class="flex items-center gap-2">
				<p class={['text-sm font-medium', !module.visible && 'text-muted']}>
					{module.name}
				</p>
				{#if module.completed}
					<span class="flex items-center gap-1 text-[12px] text-success" title="Terminé">
						<Check size={13} aria-hidden="true" /><span class="sr-only">Terminé</span>
					</span>
				{/if}
			</div>
			{#if description}
				<p class="mt-0.5 line-clamp-2 text-[13px] whitespace-pre-line text-muted">
					{description}
				</p>
			{/if}

			{#if module.files.length > 0 && (module.modName === 'resource' || module.modName === 'folder')}
				<ul class="mt-2 space-y-1">
					{#each module.files as file (fileKey(file))}
						{@const key = fileKey(file)}
						{@const localPath = downloaded[key] ?? file.localPath}
						{@const modified = parseDate(file.timeModified)}
						<li
							class="group flex items-center gap-3 rounded-control border border-border bg-surface-muted/50 px-3 py-2"
						>
							<File size={15} class="shrink-0 text-muted" aria-hidden="true" />
							<div class="min-w-0 flex-1">
								<p class="truncate text-[13px] font-medium" title={file.fileName}>
									{file.filePath !== '/'
										? file.filePath.replace(/^\//, '')
										: ''}{file.fileName}
								</p>
								<p class="text-[12px] text-muted">
									{formatSize(file.fileSize)}
									{#if modified}· modifié le {formatShortDate(modified)}{/if}
									{#if localPath}· <span class="text-success">
											sur cet ordinateur
										</span>{/if}
								</p>
							</div>
							{#if downloading[key]}
								<Spinner
									size="sm"
									class="text-muted"
									label="Téléchargement de {file.fileName}"
								/>
							{:else if localPath}
								{@const path = localPath}
								<button
									type="button"
									class="rounded-md px-2 py-1 text-[13px] font-medium text-primary hover:bg-primary-soft"
									onclick={() => void openLocalFile(path)}
								>
									Ouvrir
								</button>
								<button
									type="button"
									class="rounded-md p-1.5 text-muted hover:bg-surface-hover hover:text-foreground"
									aria-label="Afficher {file.fileName} dans l'Explorateur"
									title="Afficher dans l'Explorateur"
									onclick={() => void revealLocalFile(path)}
								>
									<FolderOpen size={15} aria-hidden="true" />
								</button>
							{:else}
								<button
									type="button"
									class="flex items-center gap-1.5 rounded-md px-2 py-1 text-[13px] font-medium text-primary hover:bg-primary-soft"
									aria-label="Télécharger {file.fileName}"
									onclick={() => void download(file)}
								>
									<Download size={14} aria-hidden="true" />
									Télécharger
								</button>
							{/if}
						</li>
					{/each}
				</ul>
			{/if}
		</div>
		{#if module.url && (module.modName !== 'resource' || module.files.length === 0)}
			{@const url = module.url}
			<button
				type="button"
				class="flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 text-[13px] font-medium text-muted hover:bg-surface-hover hover:text-foreground"
				aria-label="Ouvrir {module.name} dans le navigateur"
				title="Ouvrir dans le navigateur"
				onclick={() => void openExternal(url)}
			>
				<ExternalLink size={14} aria-hidden="true" />
				<span class="hidden sm:inline">Ouvrir</span>
			</button>
		{/if}
	</div>
</li>
