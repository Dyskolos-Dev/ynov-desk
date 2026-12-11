<script lang="ts">
	import AppWindow from '@lucide/svelte/icons/app-window';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import LogIn from '@lucide/svelte/icons/log-in';
	import Pencil from '@lucide/svelte/icons/pencil';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { untrack, type Snippet } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import GradeChip from '#lib/components/grades/GradeChip.svelte';
	import GradeTable from '#lib/components/grades/GradeTable.svelte';
	import HyperplanningGradeCard from '#lib/components/grades/HyperplanningGradeCard.svelte';
	import PortalView from '#lib/components/portal/PortalView.svelte';
	import {
		Button,
		Card,
		EmptyState,
		ErrorState,
		Segmented,
		Skeleton,
		Spinner,
		TextField
	} from '#lib/components/ui/index.js';
	import { courses, hyperplanningGrades, moodleGrades } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { formatNumber, formatRelative, parseDate, plural } from '#lib/utils/format.js';
	import {
		currentSchoolYearGrades,
		gradeTone,
		groupBySubject,
		groupGrades,
		scaleOn20,
		schoolYearStart
	} from '#lib/utils/grades.js';

	/**
	 * Notes : les notes Hyperplanning lues dans la page Hyperplanning de l'étudiant et affichées
	 * ici (par matière ou les plus récentes d'abord), la page Hyperplanning elle-même (« Ouvrir
	 * Hyperplanning », `?vue=site`) et, dans le second onglet, les notes des activités Moodle.
	 */
	type View = 'hyperplanning' | 'site' | 'moodle';

	const view = $derived.by<View>(() => {
		const value = page.url.searchParams.get('vue');
		return value === 'moodle' || value === 'site' ? value : 'hyperplanning';
	});

	function setView(value: View) {
		// Même page : seul le paramètre « vue » change.
		const href = resolve('/grades');
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- href vient de resolve()
		void goto(value === 'hyperplanning' ? href : `${href}?vue=${value}`, {
			replace: value !== 'site',
			reset: false
		});
	}

	const views: { value: 'hyperplanning' | 'moodle'; label: string }[] = [
		{ value: 'hyperplanning', label: 'Hyperplanning' },
		{ value: 'moodle', label: 'Moodle' }
	];

	// --- Hyperplanning ----------------------------------------------------------

	const hyperplanningUrl = $derived(settings.current?.hyperplanningUrl ?? null);

	let urlInput = $state('');
	let urlError = $state<string | null>(null);

	async function saveUrl(event: SubmitEvent) {
		event.preventDefault();
		const value = urlInput.trim();
		if (!value) {
			urlError = "Collez l'adresse de votre page Hyperplanning.";
			return;
		}
		urlError = null;
		if (await settings.update({ hyperplanningUrl: value })) urlInput = '';
		else urlError = settings.error?.message ?? "L'adresse n'a pas pu être enregistrée.";
	}

	// Relevé connu tout de suite, puis relecture de la page Hyperplanning à l'ouverture (au plus
	// une fois par minute tant que la lecture réussit ; toujours après un échec, par exemple au
	// retour de la page Hyperplanning où l'étudiant s'est connecté).
	const REFRESH_THROTTLE_MS = 60_000;

	$effect(() => {
		const current = view;
		const url = hyperplanningUrl;
		untrack(() => {
			if (current !== 'hyperplanning' || !url) return;
			void hyperplanningGrades.ensure().then(() => {
				const status = hyperplanningGrades.data?.status;
				const recent =
					hyperplanningGrades.refreshedAt !== null &&
					Date.now() - hyperplanningGrades.refreshedAt < REFRESH_THROTTLE_MS;
				if (status === 'ok' && recent) return;
				void hyperplanningGrades.refresh();
			});
		});
	});

	type Order = 'subject' | 'latest';
	let order = $state<Order>('subject');
	const orders: { value: Order; label: string }[] = [
		{ value: 'subject', label: 'Par matière' },
		{ value: 'latest', label: 'Plus récentes' }
	];

	const hp = $derived(hyperplanningGrades.data);
	const report = $derived(hp?.report ?? null);
	const subjects = $derived(report ? groupBySubject(report) : []);
	const fetchedAt = $derived(parseDate(hp?.fetchedAt));
	const overall = $derived(report ? scaleOn20(report.overallAverage, report.overallOutOf) : null);
	const overallClass = $derived(
		report ? scaleOn20(report.overallClassAverage, report.overallOutOf) : null
	);
	const problem = $derived(
		hp &&
			(hp.status === 'signedOut' ||
				hp.status === 'unrecognized' ||
				hp.status === 'unavailable')
			? hp
			: null
	);

	// --- Moodle -------------------------------------------------------------------

	$effect(() => {
		const current = view;
		const moodle = session.moodleConnected;
		untrack(() => {
			if (current === 'moodle' && moodle) {
				void moodleGrades.ensure();
				// Les cours datent les notes sans date (filtre de l'année scolaire).
				void courses.ensure();
			}
		});
	});

	// Seulement les notes de l'année scolaire en cours (depuis le 1er septembre).
	const yearStart = schoolYearStart(new Date());
	const yearLabel = `${yearStart.getFullYear()}-${yearStart.getFullYear() + 1}`;
	const schoolYear = $derived(
		currentSchoolYearGrades(moodleGrades.data ?? [], courses.data ?? [], new Date())
	);
	const moodleCourses = $derived(
		groupGrades(schoolYear.grades, (grade) => grade.courseName).sort((a, b) =>
			a.name.localeCompare(b.name, 'fr')
		)
	);
</script>

<svelte:head>
	<title>Notes · Ynov Desktop</title>
</svelte:head>

{#snippet heading()}
	<h1 class="font-display text-title font-semibold">Notes</h1>
	<Segmented
		label="Source des notes"
		options={views}
		value={view === 'moodle' ? 'moodle' : 'hyperplanning'}
		onchange={setView}
	/>
{/snippet}

{#snippet toolbar(actions?: Snippet)}
	<div class="mb-5 flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-3">
		<div class="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-2">{@render heading()}</div>
		{#if actions}
			<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>
		{/if}
	</div>
{/snippet}

{#snippet editAddress()}
	<a
		href={resolve('/settings')}
		class="inline-flex h-8 items-center gap-1.5 rounded-pill px-3.5 text-caption font-medium whitespace-nowrap transition-colors hover:bg-surface-hover"
		title="Modifier l'adresse de la page Hyperplanning"
		aria-label="Modifier l'adresse de la page Hyperplanning"
	>
		<Pencil size={15} aria-hidden="true" />
		<span class="hidden lg:inline">Modifier l'adresse</span>
	</a>
{/snippet}

{#snippet openSite(label = 'Ouvrir Hyperplanning', variant: 'secondary' | 'primary' = 'secondary')}
	<Button {variant} size="sm" onclick={() => setView('site')}>
		<AppWindow size={14} aria-hidden="true" />
		{label}
	</Button>
{/snippet}

{#snippet notConfigured()}
	{#if settings.current}
		<Card class="mx-auto max-w-2xl">
			<EmptyState
				icon={GraduationCap}
				title="Ajoutez votre page Hyperplanning"
				description="Vos notes se consultent sur Hyperplanning : collez ici l'adresse de la page où vous les voyez d'habitude (copiez-la depuis la barre d'adresse de votre navigateur). Ynov Desktop y lira vos notes pour les afficher ici, et votre connexion sera gardée."
			>
				{#snippet action()}
					<form class="w-full max-w-md space-y-3 text-left" onsubmit={saveUrl}>
						<TextField
							label="Adresse de la page Hyperplanning"
							type="url"
							inputmode="url"
							spellcheck={false}
							autocomplete="off"
							placeholder="https://…index-education.net/hp/etudiant"
							hint="Elle se change ensuite dans Paramètres → Adresses des services."
							error={urlError}
							bind:value={urlInput}
						/>
						<Button type="submit" loading={settings.saving}>Afficher mes notes</Button>
					</form>
				{/snippet}
			</EmptyState>
		</Card>
	{:else if settings.error}
		<Card class="mx-auto max-w-2xl">
			<ErrorState
				error={settings.error}
				retrying={settings.loading}
				onretry={() => void settings.load()}
			/>
		</Card>
	{:else}
		<Card class="mx-auto max-w-2xl">
			<Skeleton class="mb-4 h-5 w-1/3 rounded-pill" />
			<Skeleton lines={3} />
		</Card>
	{/if}
{/snippet}

{#snippet hpSkeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<Card>
				<Skeleton class="mb-4 h-5 w-1/3 rounded-pill" />
				<Skeleton lines={3} />
			</Card>
		{/each}
	</div>
{/snippet}

{#if view === 'site'}
	{#if hyperplanningUrl}
		{#snippet siteHeading()}
			<Button
				variant="secondary"
				size="sm"
				onclick={() => setView('hyperplanning')}
				title="Revenir à mes notes"
			>
				<ArrowLeft size={14} aria-hidden="true" />
				Mes notes
			</Button>
			{@render heading()}
		{/snippet}
		<PortalView site="hyperplanning" name="Hyperplanning" header={siteHeading}>
			{#snippet actions()}
				{@render editAddress()}
			{/snippet}
		</PortalView>
	{:else}
		{@render toolbar()}
		<div class="min-h-0 flex-1 overflow-y-auto">{@render notConfigured()}</div>
	{/if}
{:else if view === 'hyperplanning'}
	{#snippet hpActions()}
		{#if hyperplanningUrl}
			{#if report && report.grades.length > 0}
				<Segmented
					label="Ordre des notes"
					options={orders}
					value={order}
					onchange={(value: Order) => (order = value)}
				/>
			{/if}
			<Button
				variant="ghost"
				size="sm"
				loading={hyperplanningGrades.refreshing}
				onclick={() => void hyperplanningGrades.refresh()}
			>
				{#if !hyperplanningGrades.refreshing}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
			{@render openSite()}
		{/if}
	{/snippet}
	{@render toolbar(hpActions)}

	<div class="min-h-0 flex-1 overflow-y-auto">
		{#if !hyperplanningUrl}
			{@render notConfigured()}
		{:else}
			<div class="space-y-4">
				{#if problem?.status === 'signedOut'}
					<Card>
						<EmptyState
							icon={LogIn}
							tone="warning"
							title="Connexion à Hyperplanning nécessaire"
							description={problem.message ?? ''}
							class="py-6"
						>
							{#snippet action()}
								{@render openSite(
									'Ouvrir Hyperplanning pour me connecter',
									'primary'
								)}
							{/snippet}
						</EmptyState>
					</Card>
				{:else if problem}
					<div
						class="flex flex-wrap items-center gap-3 rounded-card bg-warning-soft px-5 py-3.5 text-sm text-warning-soft-foreground"
						role="status"
					>
						<TriangleAlert size={16} class="shrink-0" aria-hidden="true" />
						<p class="min-w-0 flex-1">{problem.message}</p>
						<Button
							variant="secondary"
							size="sm"
							loading={hyperplanningGrades.refreshing}
							onclick={() => void hyperplanningGrades.refresh()}
						>
							Réessayer
						</Button>
					</div>
				{/if}

				{#if report}
					<div class="rounded-card bg-surface px-5 py-4 shadow-card">
						<div class="flex flex-wrap items-center gap-x-6 gap-y-2">
							{#if overall !== null}
								<p class="flex items-center gap-3 text-sm font-medium">
									Moyenne générale
									<GradeChip tone={gradeTone(overall)} size="lg">
										{formatNumber(overall)}
										<span class="text-sm font-medium opacity-70">/ 20</span>
									</GradeChip>
								</p>
							{/if}
							{#if overallClass !== null}
								<p class="text-sm text-muted tabular-nums">
									Classe {formatNumber(overallClass)} / 20
								</p>
							{/if}
							{#if report.period}
								<p class="text-sm text-muted">{report.period}</p>
							{/if}
							<p class="ml-auto flex items-center gap-2 text-caption text-muted">
								{#if hyperplanningGrades.refreshing}
									<Spinner size="sm" /> Lecture d'Hyperplanning…
								{:else if fetchedAt}
									Lu sur Hyperplanning {formatRelative(fetchedAt, new Date())}
								{/if}
							</p>
						</div>
						<div
							class="mt-3.5 h-1.5 w-16 rounded-pill bg-gradient-brand"
							aria-hidden="true"
						></div>
					</div>

					{#if report.grades.length === 0}
						<Card>
							<EmptyState
								icon={GraduationCap}
								title="Pas encore de note"
								description="Vos notes Hyperplanning s'afficheront ici dès leur publication."
							/>
						</Card>
					{:else if order === 'latest'}
						<HyperplanningGradeCard
							title="Les plus récentes"
							grades={report.grades}
							showSubject
						/>
					{:else}
						{#each subjects as subject (subject.name)}
							<HyperplanningGradeCard
								title={subject.name}
								grades={subject.grades}
								average={subject.average}
								estimated={subject.estimated}
								classAverage={subject.classAverage}
							/>
						{/each}
					{/if}
				{:else if hyperplanningGrades.error}
					<Card>
						<ErrorState
							error={hyperplanningGrades.error}
							retrying={hyperplanningGrades.refreshing}
							onretry={() => void hyperplanningGrades.refresh()}
						/>
					</Card>
				{:else if hyperplanningGrades.refreshing || !hp || hp.status === 'idle' || hp.status === 'ok'}
					{#if hyperplanningGrades.refreshing}
						<p class="flex items-center gap-2 text-sm text-muted" role="status">
							<Spinner size="sm" />
							Lecture de vos notes sur Hyperplanning… (jusqu'à une minute la première fois)
						</p>
					{/if}
					{@render hpSkeleton()}
				{/if}
			</div>
		{/if}
	</div>
{:else}
	{#snippet refresh()}
		{#if session.moodleConnected}
			<Button
				variant="secondary"
				size="sm"
				loading={moodleGrades.loading}
				onclick={() => void moodleGrades.load()}
			>
				{#if !moodleGrades.loading}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
		{/if}
	{/snippet}
	{@render toolbar(refresh)}

	{#snippet skeleton()}
		<div class="space-y-4" aria-busy="true">
			{#each { length: 3 }, index (index)}
				<Card>
					<Skeleton class="mb-4 h-5 w-1/3 rounded-pill" />
					<Skeleton lines={3} />
				</Card>
			{/each}
		</div>
	{/snippet}

	<div class="min-h-0 flex-1 overflow-y-auto">
		<ConnectGate
			service="moodle"
			description="Les notes de vos cours Moodle apparaîtront ici."
			loading={skeleton}
		>
			{#if moodleGrades.data}
				<p class="mb-4 text-sm text-muted">
					Année scolaire {yearLabel} : notes depuis le 1er septembre.
					{#if schoolYear.hiddenUndated > 0}
						{plural(
							schoolYear.hiddenUndated,
							'note sans date masquée',
							'notes sans date masquées'
						)}
						(cours d'une année précédente ou non daté).
					{/if}
				</p>
				{#if moodleCourses.length === 0}
					<Card>
						<EmptyState
							icon={GraduationCap}
							title="Aucune note Moodle cette année"
							description="Aucune activité notée dans vos cours depuis le 1er septembre."
						/>
					</Card>
				{:else}
					<div class="space-y-4">
						{#each moodleCourses as course (course.name)}
							<GradeTable group={course} />
						{/each}
					</div>
				{/if}
			{:else if moodleGrades.error}
				<Card>
					<ErrorState
						error={moodleGrades.error}
						service="moodle"
						retrying={moodleGrades.loading}
						onretry={() => void moodleGrades.load()}
					/>
				</Card>
			{:else}
				{@render skeleton()}
			{/if}
		</ConnectGate>
	</div>
{/if}
