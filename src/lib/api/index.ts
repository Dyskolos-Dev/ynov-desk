/**
 * Client IPC typé : une fonction par commande Tauri déclarée dans `src-tauri/src/lib.rs`.
 *
 * Toutes les fonctions rejettent avec une `ApiError` (`kind` + `message`), jamais avec
 * une valeur brute. Les noms des paramètres sont en camelCase : Tauri les convertit vers
 * les paramètres snake_case des commandes Rust (`courseId` → `course_id`).
 */
import { invoke, type InvokeArgs } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import type {
	Absence,
	AppError,
	AppErrorKind,
	Assignment,
	AuthState,
	CalendarEvent,
	Course,
	CourseSection,
	Credentials,
	ExtranetProfile,
	Grade,
	IcalSubscription,
	IsoDateTime,
	MoodleFile,
	MoodleNotification,
	Session,
	Settings,
	SyncProgress,
	SyncStatus,
	UpdateInfo,
	UpdateProgress
} from './types.js';

export type * from './types.js';

// ---------------------------------------------------------------------------
// Erreurs
// ---------------------------------------------------------------------------

const ERROR_KINDS: ReadonlySet<string> = new Set<AppErrorKind>([
	'notImplemented',
	'notAuthenticated',
	'invalidInput',
	'network',
	'parse',
	'database',
	'secrets',
	'io',
	'updater',
	'internal'
]);

/** Erreur levée par les fonctions de ce module. */
export class ApiError extends Error implements AppError {
	readonly kind: AppErrorKind;
	/** Commande Tauri qui a échoué. */
	readonly command: string;

	constructor(command: string, kind: AppErrorKind, message: string) {
		super(message);
		this.name = 'ApiError';
		this.kind = kind;
		this.command = command;
	}
}

function isAppError(value: unknown): value is AppError {
	if (typeof value !== 'object' || value === null) return false;
	const { kind, message } = value as Record<string, unknown>;
	return typeof kind === 'string' && ERROR_KINDS.has(kind) && typeof message === 'string';
}

/** Convertit n'importe quel rejet d'`invoke` en `ApiError`. */
export function toApiError(command: string, error: unknown): ApiError {
	if (error instanceof ApiError) return error;
	if (isAppError(error)) return new ApiError(command, error.kind, error.message);
	// Erreurs propres à Tauri (commande inconnue, paramètres invalides…) : simple chaîne.
	if (typeof error === 'string') return new ApiError(command, 'internal', error);
	if (error instanceof Error) return new ApiError(command, 'internal', error.message);
	return new ApiError(command, 'internal', String(error));
}

/** `true` si l'erreur signale une commande pas encore implémentée. */
export function isNotImplemented(error: unknown): boolean {
	return error instanceof ApiError && error.kind === 'notImplemented';
}

/** `true` si l'erreur demande une (re)connexion. */
export function isNotAuthenticated(error: unknown): boolean {
	return error instanceof ApiError && error.kind === 'notAuthenticated';
}

async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
	try {
		return await invoke<T>(command, args);
	} catch (error) {
		throw toApiError(command, error);
	}
}

function toIso(date: Date | IsoDateTime): IsoDateTime {
	return typeof date === 'string' ? date : date.toISOString();
}

// ---------------------------------------------------------------------------
// Authentification (src-tauri/src/auth)
// ---------------------------------------------------------------------------

/** Connexion à Moodle par SSO. */
export function moodleLogin(): Promise<Session> {
	return call('moodle_login');
}

export function moodleLogout(): Promise<void> {
	return call('moodle_logout');
}

/** État de connexion aux deux services. */
export function authStatus(): Promise<AuthState> {
	return call('auth_status');
}

/** Connexion à l'extranet : par formulaire avec `credentials`, sinon par fenêtre de connexion. */
export function extranetLogin(credentials: Credentials | null = null): Promise<Session> {
	return call('extranet_login', { credentials });
}

export function extranetLogout(): Promise<void> {
	return call('extranet_logout');
}

// ---------------------------------------------------------------------------
// Moodle (src-tauri/src/moodle)
// ---------------------------------------------------------------------------

export function listCourses(): Promise<Course[]> {
	return call('list_courses');
}

export function getCourseContents(courseId: number): Promise<CourseSection[]> {
	return call('get_course_contents', { courseId });
}

/** Télécharge un fichier de cours et renvoie son chemin local absolu. */
export function downloadFile(courseId: number, file: MoodleFile): Promise<string> {
	return call('download_file', { courseId, file });
}

export function syncCourseFiles(courseId: number): Promise<SyncStatus> {
	return call('sync_course_files', { courseId });
}

export function listAssignments(): Promise<Assignment[]> {
	return call('list_assignments');
}

export function listNotifications(): Promise<MoodleNotification[]> {
	return call('list_notifications');
}

/** Notes Moodle d'un cours, ou de tous les cours si `courseId` est `null`. */
export function listGrades(courseId: number | null = null): Promise<Grade[]> {
	return call('list_grades', { courseId });
}

// ---------------------------------------------------------------------------
// Extranet (src-tauri/src/extranet)
// ---------------------------------------------------------------------------

export function extranetProfile(): Promise<ExtranetProfile> {
	return call('extranet_profile');
}

export function extranetGrades(): Promise<Grade[]> {
	return call('extranet_grades');
}

export function extranetAbsences(): Promise<Absence[]> {
	return call('extranet_absences');
}

export function extranetSchedule(
	from: Date | IsoDateTime,
	to: Date | IsoDateTime
): Promise<CalendarEvent[]> {
	return call('extranet_schedule', { from: toIso(from), to: toIso(to) });
}

// ---------------------------------------------------------------------------
// Calendrier (src-tauri/src/calendar)
// ---------------------------------------------------------------------------

/** Événements de toutes les sources entre `from` et `to`. */
export function listEvents(
	from: Date | IsoDateTime,
	to: Date | IsoDateTime
): Promise<CalendarEvent[]> {
	return call('list_events', { from: toIso(from), to: toIso(to) });
}

export function addIcalSubscription(
	name: string,
	url: string,
	color: string
): Promise<IcalSubscription> {
	return call('add_ical_subscription', { name, url, color });
}

export function removeIcalSubscription(id: string): Promise<void> {
	return call('remove_ical_subscription', { id });
}

export function listIcalSubscriptions(): Promise<IcalSubscription[]> {
	return call('list_ical_subscriptions');
}

export function refreshCalendars(): Promise<SyncStatus> {
	return call('refresh_calendars');
}

// ---------------------------------------------------------------------------
// Mises à jour (src-tauri/src/updater)
// ---------------------------------------------------------------------------

export function checkUpdate(): Promise<UpdateInfo> {
	return call('check_update');
}

/** Télécharge et installe la mise à jour puis redémarre (voir `onUpdateProgress`). */
export function installUpdate(): Promise<void> {
	return call('install_update');
}

// ---------------------------------------------------------------------------
// Réglages (src-tauri/src/settings.rs)
// ---------------------------------------------------------------------------

export function getSettings(): Promise<Settings> {
	return call('get_settings');
}

/** Valide et enregistre les réglages ; renvoie les réglages normalisés. */
export function saveSettings(settings: Settings): Promise<Settings> {
	return call('save_settings', { settings });
}

// ---------------------------------------------------------------------------
// Événements émis par le backend
// ---------------------------------------------------------------------------

export const EVENTS = {
	/** Charge utile : `Settings`. */
	settingsChanged: 'settings-changed',
	/** Charge utile : `UpdateProgress`. */
	updateProgress: 'update-progress',
	/** Charge utile : `UpdateInfo` (émis au démarrage puis toutes les 6 h si une version est disponible). */
	updateAvailable: 'update-available',
	/** Charge utile : `AuthState` (après connexion, déconnexion ou expiration d'une session). */
	authChanged: 'auth-changed',
	/** Charge utile : `SyncProgress` (téléchargement / synchronisation des fichiers d'un cours). */
	syncProgress: 'sync-progress'
} as const;

export function onUpdateAvailable(handler: (info: UpdateInfo) => void): Promise<UnlistenFn> {
	return listen<UpdateInfo>(EVENTS.updateAvailable, (event) => handler(event.payload));
}

export function onAuthChanged(handler: (state: AuthState) => void): Promise<UnlistenFn> {
	return listen<AuthState>(EVENTS.authChanged, (event) => handler(event.payload));
}

export function onSyncProgress(handler: (progress: SyncProgress) => void): Promise<UnlistenFn> {
	return listen<SyncProgress>(EVENTS.syncProgress, (event) => handler(event.payload));
}

export function onSettingsChanged(handler: (settings: Settings) => void): Promise<UnlistenFn> {
	return listen<Settings>(EVENTS.settingsChanged, (event) => handler(event.payload));
}

export function onUpdateProgress(handler: (progress: UpdateProgress) => void): Promise<UnlistenFn> {
	return listen<UpdateProgress>(EVENTS.updateProgress, (event) => handler(event.payload));
}
