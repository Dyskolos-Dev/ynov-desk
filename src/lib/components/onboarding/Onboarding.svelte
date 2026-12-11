<script lang="ts">
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import LogIn from '@lucide/svelte/icons/log-in';
	import { onMount } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { fade } from 'svelte/transition';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		addIcalSubscription,
		listIcalSubscriptions,
		toApiError,
		ynovSsoSave,
		ynovSsoStatus
	} from '#lib/api/index.js';
	import type { IcalSubscription, YnovSsoStatus } from '#lib/api/types.js';
	import { ACCENTS } from '#lib/appearance.js';
	import Signature from '#lib/components/auth/Signature.svelte';
	import { Button, ProgressBar } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { PRESET_COLORS } from '#lib/utils/calendar.js';
	import { describeError } from '#lib/utils/errors.js';
	import { motion } from '#lib/utils/motion.js';

	import { checkHttpsLink } from './links.js';
	import { onboarding } from './onboarding.svelte.js';
	import StepAccount from './StepAccount.svelte';
	import StepDone, { type SummaryItem } from './StepDone.svelte';
	import StepHyperplanning from './StepHyperplanning.svelte';
	import StepMoodle from './StepMoodle.svelte';
	import StepPreferences from './StepPreferences.svelte';
	import StepTimetable from './StepTimetable.svelte';
	import StepWelcome from './StepWelcome.svelte';

	/**
	 * Assistant de configuration en plein écran : premier lancement, ou relancé depuis
	 * Paramètres. Chaque étape facultative peut être passée ; « Continuer » (ou Entrée) enregistre
	 * ce qui a été saisi à l'étape avant de passer à la suivante.
	 */

	type StepId =
		'welcome' | 'account' | 'moodle' | 'hyperplanning' | 'timetable' | 'preferences' | 'done';

	const STEPS: readonly { id: StepId; label: string; optional: boolean }[] = [
		{ id: 'welcome', label: 'Bienvenue', optional: false },
		{ id: 'account', label: 'Compte YNOV', optional: true },
		{ id: 'moodle', label: 'Moodle', optional: true },
		{ id: 'hyperplanning', label: 'Hyperplanning', optional: true },
		{ id: 'timetable', label: 'Emploi du temps', optional: true },
		{ id: 'preferences', label: 'Préférences', optional: false },
		{ id: 'done', label: "C'est prêt", optional: false }
	];
	const LAST = STEPS.length - 1;
	const ICAL_NAME = 'Emploi du temps';

	let index = $state(0);
	/** Sens du dernier déplacement : 1 = suivant, -1 = précédent (sens du glissement). */
	let direction = $state(1);
	let busy = $state(false);

	const step = $derived(STEPS[index] ?? STEPS[0]!);
	/** Remplissage de la barre de progression (au dégradé du logo) : l'étape en cours comptée. */
	const progress = $derived(((index + 1) / STEPS.length) * 100);

	// --- Compte YNOV ----------------------------------------------------------
	let ssoStatus = $state<YnovSsoStatus | null>(null);
	let email = $state('');
	// Mot de passe : effacé dès l'enregistrement (réussi ou non) et quand on passe l'étape.
	let password = $state('');
	let emailError = $state<string | null>(null);
	let passwordError = $state<string | null>(null);
	let accountError = $state<string | null>(null);

	// --- Hyperplanning --------------------------------------------------------
	let hpUrl = $state(settings.current?.hyperplanningUrl ?? '');
	let hpTouched = $state(false);
	let hpSaveError = $state<string | null>(null);
	const hpCheck = $derived(checkHttpsLink(hpUrl));

	// --- Emploi du temps ------------------------------------------------------
	let icalUrl = $state('');
	let icalTouched = $state(false);
	let icalSaveError = $state<string | null>(null);
	let subscriptions = $state<IcalSubscription[]>([]);
	const icalCheck = $derived(checkHttpsLink(icalUrl, { webcal: true }));

	onMount(() => {
		ynovSsoStatus()
			.then((status) => {
				ssoStatus = status;
				email = status.email ?? '';
			})
			.catch((error: unknown) => {
				ssoStatus = { email: null, hasPassword: false };
				accountError = toApiError('ynov_sso_status', error).message;
			});
		listIcalSubscriptions()
			.then((list) => (subscriptions = list))
			.catch(() => {
				// Liste illisible : l'étape propose simplement d'ajouter un lien.
			});
		return () => {
			password = '';
		};
	});

	function clearErrors() {
		emailError = passwordError = accountError = null;
		hpSaveError = icalSaveError = null;
		hpTouched = icalTouched = false;
	}

	function go(target: number) {
		if (target < 0 || target > LAST || busy) return;
		direction = target > index ? 1 : -1;
		clearErrors();
		index = target;
	}

	// --- Actions de chaque étape ---------------------------------------------

	async function saveAccount(): Promise<boolean> {
		const address = email.trim();
		const saved = ssoStatus?.email ?? null;
		if (!address && !password) {
			if (saved) return true;
			emailError = 'Saisissez votre adresse e-mail YNOV, ou cliquez sur « Passer ».';
			return false;
		}
		if (address === saved && !password) return true;
		if (!/^[^\s@]+@[^\s@]+$/.test(address)) {
			emailError = 'Adresse incomplète : prenom.nom@ynov.com, par exemple.';
			return false;
		}
		if (!password && !ssoStatus?.hasPassword) {
			passwordError = 'Saisissez votre mot de passe YNOV.';
			return false;
		}
		try {
			ssoStatus = await ynovSsoSave(address, password);
			email = ssoStatus.email ?? address;
			return true;
		} catch (error) {
			accountError = toApiError('ynov_sso_save', error).message;
			return false;
		} finally {
			password = '';
		}
	}

	async function saveHyperplanning(): Promise<boolean> {
		const saved = settings.current?.hyperplanningUrl ?? null;
		if (!hpUrl.trim()) {
			if (saved) return true;
			hpSaveError = 'Collez votre lien Hyperplanning, ou cliquez sur « Passer ».';
			return false;
		}
		hpTouched = true;
		if (!hpCheck.url) return false;
		if (hpCheck.url === saved) return true;
		if (await settings.update({ hyperplanningUrl: hpCheck.url })) {
			hpUrl = settings.current?.hyperplanningUrl ?? hpCheck.url;
			return true;
		}
		hpSaveError = settings.error?.message ?? "Le lien n'a pas pu être enregistré.";
		return false;
	}

	async function saveTimetable(): Promise<boolean> {
		if (!icalUrl.trim()) {
			if (subscriptions.length > 0) return true;
			icalSaveError =
				'Collez le lien iCal de votre emploi du temps, ou cliquez sur « Passer ».';
			return false;
		}
		icalTouched = true;
		const url = icalCheck.url;
		if (!url) return false;
		if (!subscriptions.some((subscription) => subscription.url === url)) {
			try {
				const created = await addIcalSubscription(
					ICAL_NAME,
					url,
					PRESET_COLORS[0] ?? '#0a84ff'
				);
				subscriptions = [...subscriptions, created];
			} catch (error) {
				icalSaveError = describeError(error).message;
				return false;
			}
		}
		icalUrl = '';
		return true;
	}

	async function finish() {
		await onboarding.finish();
		await goto(resolve('/'));
	}

	/** « Continuer » : enregistre l'étape, puis passe à la suivante si tout s'est bien passé. */
	async function next() {
		if (busy) return;
		busy = true;
		clearErrors();
		let ok = true;
		try {
			switch (step.id) {
				case 'account':
					ok = await saveAccount();
					break;
				case 'moodle':
					// Après la connexion, on reste sur l'étape pour montrer qu'elle a réussi.
					if (!session.moodleConnected) {
						await session.login('moodle');
						ok = false;
					}
					break;
				case 'hyperplanning':
					ok = await saveHyperplanning();
					break;
				case 'timetable':
					ok = await saveTimetable();
					break;
				case 'done':
					await finish();
					return;
			}
		} finally {
			busy = false;
		}
		if (ok) go(index + 1);
	}

	function skip() {
		password = '';
		go(index + 1);
	}

	function onsubmit(event: SubmitEvent) {
		event.preventDefault();
		void next();
	}

	/**
	 * Entrée hors d'un champ ou d'un bouton (titre de l'étape qui a le focus, page…) : « Continuer ».
	 * Dans un champ, Entrée envoie le formulaire, ce qui revient au même.
	 */
	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || event.defaultPrevented) return;
		if (event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
		const target = event.target as HTMLElement | null;
		if (target?.closest('input, textarea, select, button, a, [role="switch"], [role="radio"]'))
			return;
		event.preventDefault();
		void next();
	}

	// --- Bas de page et récapitulatif ----------------------------------------

	const continueLabel = $derived.by(() => {
		switch (step.id) {
			case 'welcome':
				return 'Commencer';
			case 'account':
				return password || email.trim() !== (ssoStatus?.email ?? '')
					? 'Enregistrer et continuer'
					: 'Continuer';
			case 'moodle':
				return session.moodleConnected ? 'Continuer' : 'Se connecter à Moodle';
			case 'hyperplanning':
				return hpUrl.trim() && hpUrl.trim() !== (settings.current?.hyperplanningUrl ?? '')
					? 'Enregistrer et continuer'
					: 'Continuer';
			case 'timetable':
				return icalUrl.trim() ? 'Ajouter et continuer' : 'Continuer';
			case 'done':
				return "Aller à l'accueil";
			default:
				return 'Continuer';
		}
	});

	/** Étape facultative déjà remplie : « Passer » n'a plus de sens. */
	const stepSatisfied = $derived.by(() => {
		switch (step.id) {
			case 'account':
				return Boolean(ssoStatus?.email);
			case 'moodle':
				return session.moodleConnected;
			case 'hyperplanning':
				return Boolean(settings.current?.hyperplanningUrl);
			case 'timetable':
				return subscriptions.length > 0;
			default:
				return true;
		}
	});

	const THEME_LABELS = { system: 'thème du système', light: 'thème clair', dark: 'thème sombre' };

	const summary = $derived.by((): SummaryItem[] => {
		const current = settings.current;
		const moodle = session.auth.moodle;
		const accent = ACCENTS.find((item) => item.value === current?.accent)?.label ?? '';
		return [
			{
				label: 'Compte YNOV',
				done: Boolean(ssoStatus?.email),
				detail: ssoStatus?.email ?? 'Passé : Paramètres → Compte YNOV'
			},
			{
				label: 'Moodle',
				done: moodle !== null,
				detail: moodle
					? `Connecté${moodle.fullName ? ` : ${moodle.fullName}` : ''}`
					: "Passé : bouton « Se connecter » sur l'accueil"
			},
			{
				label: 'Hyperplanning',
				done: Boolean(current?.hyperplanningUrl),
				detail: current?.hyperplanningUrl
					? 'Lien enregistré : rubrique Notes'
					: 'Passé : Paramètres → Adresses des services'
			},
			{
				label: 'Emploi du temps',
				done: subscriptions.length > 0,
				detail:
					subscriptions.length > 0
						? subscriptions.map((subscription) => subscription.name).join(', ')
						: 'Passé : Calendrier → Abonnements'
			},
			{
				label: 'Préférences',
				done: true,
				detail: current
					? `${accent}, ${THEME_LABELS[current.theme]}${current.notificationsEnabled ? ', notifications activées' : ''}`
					: 'Par défaut'
			}
		];
	});

	/** Glissement horizontal dans le sens du déplacement, avec fondu. */
	function slide(_node: Element, { out = false }: { out?: boolean } = {}) {
		const offset = (out ? -1 : 1) * direction * 40;
		return {
			duration: motion(out ? 180 : 320),
			delay: out ? 0 : motion(60),
			easing: cubicOut,
			css: (t: number, u: number) =>
				`opacity: ${t}; transform: translateX(${u * offset}px) scale(${0.985 + 0.015 * t});`
		};
	}
</script>

<svelte:window {onkeydown} />

<div
	class="onboarding fixed inset-0 z-40 overflow-y-auto bg-background"
	transition:fade={{ duration: motion(200) }}
>
	<div class="glow glow-a" aria-hidden="true"></div>
	<div class="glow glow-b" aria-hidden="true"></div>

	<main
		id="contenu"
		aria-label="Assistant de configuration"
		class="relative flex min-h-full flex-col items-center justify-center px-6 py-10"
	>
		<div class="w-full max-w-xl">
			<!-- En-tête : signature et progression au dégradé du logo. -->
			<div class="mb-4 flex flex-wrap items-center gap-x-3 gap-y-1">
				<Signature layout="inline" />
				<span class="ml-auto text-caption text-muted tabular-nums" aria-live="polite">
					Étape {index + 1} sur {STEPS.length} · {step.label}
				</span>
			</div>
			<ProgressBar value={progress} label="Progression de la configuration" gradient />
			<ol class="sr-only" aria-label="Étapes de la configuration">
				{#each STEPS as item, i (item.id)}
					<li aria-current={i === index ? 'step' : undefined}>
						{item.label}{i < index ? ' (fait)' : i === index ? ' (en cours)' : ''}
					</li>
				{/each}
			</ol>

			<form class="card mt-6 rounded-card-xl shadow-overlay" novalidate {onsubmit}>
				<div class="grid overflow-hidden px-7 pt-8 pb-7 sm:px-10 sm:pt-10">
					{#key step.id}
						<div class="[grid-area:1/1]" in:slide out:slide={{ out: true }}>
							{#if step.id === 'welcome'}
								<StepWelcome />
							{:else if step.id === 'account'}
								<StepAccount
									status={ssoStatus}
									bind:email
									bind:password
									{emailError}
									{passwordError}
									error={accountError}
								/>
							{:else if step.id === 'moodle'}
								<StepMoodle />
							{:else if step.id === 'hyperplanning'}
								<StepHyperplanning
									bind:url={hpUrl}
									error={hpSaveError ?? (hpTouched ? hpCheck.error : null)}
									ontouch={() => (hpTouched = true)}
								/>
							{:else if step.id === 'timetable'}
								<StepTimetable
									bind:url={icalUrl}
									{subscriptions}
									error={icalSaveError ?? (icalTouched ? icalCheck.error : null)}
									ontouch={() => (icalTouched = true)}
								/>
							{:else if step.id === 'preferences' && settings.current}
								<StepPreferences current={settings.current} />
							{:else if step.id === 'done'}
								<StepDone items={summary} />
							{/if}
						</div>
					{/key}
				</div>

				<div
					class="flex flex-wrap items-center gap-2 rounded-b-card-xl border-t border-border bg-surface-muted/60 px-7 py-5 sm:px-10"
				>
					{#if index > 0 && index < LAST}
						<Button
							variant="ghost"
							size="lg"
							disabled={busy}
							onclick={() => go(index - 1)}
						>
							<ArrowLeft size={16} aria-hidden="true" />
							Retour
						</Button>
					{/if}
					<div class="flex-1"></div>
					{#if step.optional && !stepSatisfied}
						<Button variant="secondary" size="lg" disabled={busy} onclick={skip}>
							Passer
						</Button>
					{/if}
					<Button
						type="submit"
						size="lg"
						loading={busy}
						class="min-w-36 shadow-halo! disabled:shadow-none!"
					>
						{#if step.id === 'moodle' && !session.moodleConnected && !busy}
							<LogIn size={16} aria-hidden="true" />
						{/if}
						{continueLabel}
						{#if step.id !== 'moodle' || session.moodleConnected}
							<ArrowRight size={16} aria-hidden="true" />
						{/if}
					</Button>
				</div>
			</form>

			<p class="mt-4 text-center text-caption text-muted">
				Appuyez sur <kbd class="font-sans font-medium">Entrée</kbd> pour continuer. Tout se retrouve
				ensuite dans Paramètres.
			</p>
		</div>
	</main>
</div>

<style>
	.card {
		background: color-mix(in oklch, var(--surface) 92%, transparent);
		backdrop-filter: blur(12px);
	}

	.glow {
		position: absolute;
		border-radius: 9999px;
		filter: blur(90px);
		pointer-events: none;
		transition: background 300ms;
	}

	.glow-a {
		top: -12rem;
		left: -10rem;
		width: 38rem;
		height: 32rem;
		background: color-mix(in oklch, var(--primary) 22%, transparent);
		animation: drift 18s ease-in-out infinite alternate;
	}

	.glow-b {
		right: -10rem;
		bottom: -14rem;
		width: 34rem;
		height: 30rem;
		/* Second halo du site (sous la maquette de l'app) : le violet du logo. */
		background: color-mix(in srgb, var(--color-brand-violet) 16%, transparent);
		animation: drift 22s ease-in-out infinite alternate-reverse;
	}

	:global(.dark) .glow-a {
		background: color-mix(in oklch, var(--primary) 28%, transparent);
	}

	:global(.dark) .glow-b {
		background: color-mix(in srgb, var(--color-brand-violet) 20%, transparent);
	}

	/* Halos immobiles si Windows demande de réduire les animations. */
	@media (prefers-reduced-motion: reduce) {
		.glow {
			animation: none;
		}
	}

	@keyframes drift {
		to {
			transform: translate(4rem, 3rem) scale(1.1);
		}
	}
</style>
