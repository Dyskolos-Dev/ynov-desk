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
	AppError,
	AppErrorKind,
	Assignment,
	AuthState,
	CalendarEvent,
	Course,
	CourseSection,
	Grade,
	HyperplanningGrades,
	IcalSubscription,
	IsoDateTime,
	MoodleFile,
	MoodleNotification,
	PortalBounds,
	PortalPageLoad,
	PortalUnread,
	Session,
	ShortcutStatus,
	Settings,
	SiteId,
	SyncProgress,
	SyncStatus,
	UpdateInfo,
	UpdateProgress,
	YnovSsoStatus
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

/** État de connexion (`extranet` vaut toujours `null`). */
export function authStatus(): Promise<AuthState> {
	return call('auth_status');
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
// Sites intégrés : extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés
// (src-tauri/src/portal)
// ---------------------------------------------------------------------------

/** Affiche le site dans `bounds` (pixels logiques), en le créant au premier appel. */
export function portalShow(site: SiteId, bounds: PortalBounds): Promise<void> {
	return call('portal_show', { site, bounds });
}

/** Déplace ou redimensionne le site affiché. */
export function portalSetBounds(site: SiteId, bounds: PortalBounds): Promise<void> {
	return call('portal_set_bounds', { site, bounds });
}

/** Masque le site sans le fermer : sa page et sa session sont gardées. */
export function portalHide(site: SiteId): Promise<void> {
	return call('portal_hide', { site });
}

/** Masque tous les sites déjà ouverts, sans les fermer. */
export function portalHideAll(): Promise<void> {
	return call('portal_hide_all');
}

export function portalReload(site: SiteId): Promise<void> {
	return call('portal_reload', { site });
}

/** Revient à la page d'accueil du site (adresse des réglages). */
export function portalNavigateHome(site: SiteId): Promise<void> {
	return call('portal_navigate_home', { site });
}

/** Ouvre la page affichée dans le navigateur par défaut. */
export function portalOpenExternal(site: SiteId): Promise<void> {
	return call('portal_open_external', { site });
}

/** Messages non lus de Messagerie et Teams connus à cet instant (ensuite : `onPortalUnread`). */
export function portalUnreadCounts(): Promise<PortalUnread> {
	return call('portal_unread_counts');
}

/** Compte YNOV enregistré pour la connexion automatique (jamais le mot de passe). */
export function ynovSsoStatus(): Promise<YnovSsoStatus> {
	return call('ynov_sso_status');
}

/**
 * Enregistre le compte YNOV dans le Gestionnaire d'identification Windows. Un mot de passe vide
 * garde celui déjà enregistré.
 */
export function ynovSsoSave(email: string, password: string): Promise<YnovSsoStatus> {
	return call('ynov_sso_save', { email, password });
}

/** Oublie le compte YNOV : la connexion n'est plus remplie automatiquement. */
export function ynovSsoClear(): Promise<void> {
	return call('ynov_sso_clear');
}

// ---------------------------------------------------------------------------
// Notes Hyperplanning (src-tauri/src/hyperplanning)
// ---------------------------------------------------------------------------

/**
 * Notes Hyperplanning : le dernier relevé connu et le résultat de la dernière lecture. Avec
 * `refresh`, la page Hyperplanning est d'abord relue (jusqu'à une minute) ; le résultat arrive
 * aussi avec `onHyperplanningGrades`.
 */
export function hyperplanningGrades(refresh = false): Promise<HyperplanningGrades> {
	return call('hyperplanning_grades', { refresh });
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

/** État de l'enregistrement du raccourci global (src-tauri/src/shortcut.rs). */
export function getShortcutStatus(): Promise<ShortcutStatus> {
	return call('get_shortcut_status');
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
	syncProgress: 'sync-progress',
	/** Charge utile : `PortalPageLoad` (début et fin du chargement d'une page d'un site intégré). */
	portalPageLoad: 'portal-page-load',
	/** Charge utile : `PortalUnread` (un nombre de messages non lus de Messagerie ou Teams a changé). */
	portalUnread: 'portal-unread',
	/** Charge utile : `HyperplanningGrades` (après chaque lecture des notes Hyperplanning). */
	hyperplanningGrades: 'hyperplanning-grades'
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

export function onPortalPageLoad(handler: (load: PortalPageLoad) => void): Promise<UnlistenFn> {
	return listen<PortalPageLoad>(EVENTS.portalPageLoad, (event) => handler(event.payload));
}

export function onPortalUnread(handler: (unread: PortalUnread) => void): Promise<UnlistenFn> {
	return listen<PortalUnread>(EVENTS.portalUnread, (event) => handler(event.payload));
}

export function onHyperplanningGrades(
	handler: (grades: HyperplanningGrades) => void
): Promise<UnlistenFn> {
	return listen<HyperplanningGrades>(EVENTS.hyperplanningGrades, (event) =>
		handler(event.payload)
	);
}
