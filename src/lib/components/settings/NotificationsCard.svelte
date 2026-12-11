<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import BellRing from '@lucide/svelte/icons/bell-ring';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarClock from '@lucide/svelte/icons/calendar-clock';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import {
		isPermissionGranted,
		requestPermission,
		sendNotification
	} from '@tauri-apps/plugin-notification';

	import type {
		CourseReminderMinutes,
		DueReminderHours,
		NotificationSettings,
		Settings
	} from '#lib/api/types.js';
	import { Button, Card, Segmented, Switch } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	import SettingRow from './SettingRow.svelte';

	/**
	 * Paramètres → Notifications : l'interrupteur général des notifications Windows, puis chaque
	 * type (cours, échéances, nouvelles notes, notifications Moodle) et les délais des rappels.
	 * « Tester » affiche une notification d'exemple. Chaque choix est enregistré aussitôt ; la
	 * vérification Moodle suivante (toutes les 10 minutes) et le rappel de cours suivant (chaque
	 * minute) en tiennent compte.
	 */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const prefs = $derived(current.notifications);

	// Segmented n'accepte que des chaînes : les délais y passent sous forme de texte.
	const LEADS: { value: `${CourseReminderMinutes}`; label: string }[] = [
		{ value: '5', label: '5 min' },
		{ value: '10', label: '10 min' },
		{ value: '15', label: '15 min' },
		{ value: '30', label: '30 min' }
	];
	const HORIZONS: { value: `${DueReminderHours}`; label: string }[] = [
		{ value: '24', label: '24 h' },
		{ value: '48', label: '48 h' },
		{ value: '168', label: '1 semaine' }
	];

	function update(patch: Partial<NotificationSettings>) {
		void settings.update((latest) => ({
			notifications: { ...latest.notifications, ...patch }
		}));
	}

	// --- Notification d'exemple --------------------------------------------------

	let testing = $state(false);
	let testResult = $state<{ ok: boolean; message: string } | null>(null);

	async function test() {
		testing = true;
		testResult = null;
		try {
			let granted = await isPermissionGranted();
			if (!granted) granted = (await requestPermission()) === 'granted';
			if (!granted) {
				testResult = {
					ok: false,
					message:
						'Windows refuse les notifications de Ynov Desktop : autorisez-les dans Paramètres Windows → Système → Notifications.'
				};
				return;
			}
			sendNotification({
				title: "Ynov Desktop : notification d'essai",
				body: "Vos rappels de cours, échéances, nouvelles notes et notifications Moodle s'afficheront ainsi."
			});
			testResult = {
				ok: true,
				message:
					"Notification envoyée. Rien à l'écran ? Vérifiez les notifications et le mode « Ne pas déranger » dans les paramètres de Windows."
			};
		} catch (error) {
			testResult = {
				ok: false,
				message: `Notification impossible : ${error instanceof Error ? error.message : String(error)}`
			};
		} finally {
			testing = false;
		}
	}
</script>

{#snippet courseLead()}
	<p class="text-caption text-muted">Prévenir avant le début du cours</p>
	<Segmented
		label="Délai du rappel avant un cours"
		options={LEADS}
		value={`${prefs.courseReminderMinutes}`}
		onchange={(value) => {
			const minutes = Number(value) as CourseReminderMinutes;
			if (minutes !== prefs.courseReminderMinutes) update({ courseReminderMinutes: minutes });
		}}
	/>
{/snippet}

{#snippet dueHorizon()}
	<p class="text-caption text-muted">Prévenir quand la date limite est à moins de</p>
	<Segmented
		label="Horizon des rappels d'échéance"
		options={HORIZONS}
		value={`${prefs.dueReminderHours}`}
		onchange={(value) => {
			const hours = Number(value) as DueReminderHours;
			if (hours !== prefs.dueReminderHours) update({ dueReminderHours: hours });
		}}
	/>
{/snippet}

<Card
	title="Notifications"
	description="Notifications Windows, même quand Ynov Desktop est réduit dans la zone de notification."
>
	{#snippet actions()}
		<Button variant="secondary" size="sm" loading={testing} onclick={() => void test()}>
			{#if !testing}<BellRing size={14} aria-hidden="true" />{/if}
			Tester
		</Button>
	{/snippet}

	<ul class="divide-y divide-border">
		<SettingRow icon={Bell} color="rose">
			<Switch
				label="Afficher les notifications Windows"
				description="Désactivé, Ynov Desktop n'affiche aucune notification, quels que soient les choix ci-dessous."
				checked={current.notificationsEnabled}
				disabled={settings.saving}
				onchange={(checked: boolean) =>
					void settings.update({ notificationsEnabled: checked })}
			/>
		</SettingRow>

		{#if current.notificationsEnabled}
			<SettingRow
				icon={CalendarClock}
				color="violet"
				sub={prefs.courses ? courseLead : undefined}
			>
				<Switch
					label="Rappel avant les cours"
					description="Les cours de vos calendriers (événements avec une salle)."
					checked={prefs.courses}
					disabled={settings.saving}
					onchange={(courses: boolean) => update({ courses })}
				/>
			</SettingRow>

			<SettingRow
				icon={ClipboardList}
				color="turquoise"
				sub={prefs.deadlines ? dueHorizon : undefined}
			>
				<Switch
					label="Devoirs à rendre"
					description="Un rappel par devoir Moodle quand sa date limite approche."
					checked={prefs.deadlines}
					disabled={settings.saving}
					onchange={(deadlines: boolean) => update({ deadlines })}
				/>
			</SettingRow>

			<SettingRow icon={GraduationCap} color="rose">
				<Switch
					label="Nouvelles notes"
					description="Une note Moodle (vérifié toutes les 10 minutes) ou Hyperplanning (à l'intervalle de synchronisation) apparaît ou change. Désactivé, la page Hyperplanning n'est plus relue en arrière-plan."
					checked={prefs.grades}
					disabled={settings.saving}
					onchange={(grades: boolean) => update({ grades })}
				/>
			</SettingRow>

			<SettingRow icon={BookOpen} color="green">
				<Switch
					label="Notifications Moodle"
					description="Les nouvelles notifications de Moodle : devoirs notés, messages des forums… (vérifié toutes les 10 minutes)."
					checked={prefs.moodle}
					disabled={settings.saving}
					onchange={(moodle: boolean) => update({ moodle })}
				/>
			</SettingRow>
		{/if}
	</ul>

	{#if testResult}
		<p
			class={['mt-4 text-caption', testResult.ok ? 'text-muted' : 'text-danger']}
			role={testResult.ok ? 'status' : 'alert'}
		>
			{testResult.message}
		</p>
	{/if}
</Card>
