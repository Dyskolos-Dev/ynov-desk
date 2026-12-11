/**
 * Types du contrat IPC : miroir exact de `src-tauri/src/models.rs` et `src-tauri/src/error.rs`.
 *
 * Règles de correspondance :
 * - les champs Rust snake_case deviennent camelCase ;
 * - `Option<T>` devient `T | null` ;
 * - `DateTime<Utc>` devient `IsoDateTime` (chaîne ISO 8601 en UTC, ex. `2026-09-01T08:30:00Z`) ;
 * - les entiers et flottants deviennent `number`.
 *
 * Toute modification de models.rs doit être reportée ici à l'identique.
 */

/** Date et heure ISO 8601 (RFC 3339) en UTC. */
export type IsoDateTime = string;

// ---------------------------------------------------------------------------
// Erreurs (error.rs)
// ---------------------------------------------------------------------------

export type AppErrorKind =
	| 'notImplemented'
	| 'notAuthenticated'
	| 'invalidInput'
	| 'network'
	| 'parse'
	| 'database'
	| 'secrets'
	| 'io'
	| 'updater'
	| 'internal';

/** Erreur renvoyée par une commande : `kind` est stable, `message` est affichable tel quel. */
export interface AppError {
	kind: AppErrorKind;
	message: string;
}

// ---------------------------------------------------------------------------
// Authentification
// ---------------------------------------------------------------------------

export type AuthService = 'moodle' | 'extranet';

export interface Session {
	service: AuthService;
	/** URL de base du site sur lequel la session est ouverte. */
	siteUrl: string;
	userId: string | null;
	username: string | null;
	fullName: string | null;
	avatarUrl: string | null;
	authenticatedAt: IsoDateTime;
	expiresAt: IsoDateTime | null;
}

/** État de connexion global : `null` = non connecté au service. */
export interface AuthState {
	moodle: Session | null;
	/**
	 * Toujours `null` : l'extranet s'affiche dans l'application (site intégré) et l'on s'y
	 * connecte sur le site lui-même.
	 */
	extranet: Session | null;
}

// ---------------------------------------------------------------------------
// Moodle
// ---------------------------------------------------------------------------

export interface Course {
	id: number;
	shortName: string;
	fullName: string;
	/** Résumé HTML fourni par Moodle (à assainir avant affichage). */
	summary: string | null;
	categoryName: string | null;
	imageUrl: string | null;
	viewUrl: string;
	/** Progression en pourcentage (0 à 100). */
	progress: number | null;
	startDate: IsoDateTime | null;
	endDate: IsoDateTime | null;
	lastAccess: IsoDateTime | null;
	isFavourite: boolean;
	hidden: boolean;
}

export interface CourseSection {
	id: number;
	/** Position de la section dans le cours (0 = section générale). */
	number: number;
	name: string;
	summary: string | null;
	visible: boolean;
	modules: CourseModule[];
}

export interface CourseModule {
	id: number;
	name: string;
	/** Type de module Moodle (`resource`, `folder`, `url`, `assign`, `page`, `forum`, `quiz`…). */
	modName: string;
	url: string | null;
	description: string | null;
	visible: boolean;
	completed: boolean | null;
	files: MoodleFile[];
}

export interface MoodleFile {
	fileName: string;
	filePath: string;
	/** Taille en octets. */
	fileSize: number;
	fileUrl: string;
	mimeType: string | null;
	timeModified: IsoDateTime | null;
	/** Chemin local absolu si le fichier a déjà été téléchargé. */
	localPath: string | null;
}

export type SubmissionStatus = 'new' | 'draft' | 'submitted' | 'reopened' | 'unknown';

export interface Assignment {
	id: number;
	courseId: number;
	courseName: string | null;
	name: string;
	description: string | null;
	dueDate: IsoDateTime | null;
	cutoffDate: IsoDateTime | null;
	submissionStatus: SubmissionStatus;
	graded: boolean;
	grade: string | null;
	url: string | null;
}

export interface MoodleNotification {
	id: number;
	subject: string;
	message: string | null;
	url: string | null;
	component: string | null;
	read: boolean;
	createdAt: IsoDateTime;
}

// ---------------------------------------------------------------------------
// Notes Moodle (les notes officielles se consultent sur Hyperplanning, site intégré)
// ---------------------------------------------------------------------------

export type GradeSource = 'moodle';

export interface Grade {
	id: string;
	source: GradeSource;
	courseId: number | null;
	courseName: string;
	itemName: string;
	period: string | null;
	value: number | null;
	displayValue: string | null;
	min: number | null;
	max: number | null;
	percentage: number | null;
	coefficient: number | null;
	feedback: string | null;
	gradedAt: IsoDateTime | null;
}

// ---------------------------------------------------------------------------
// Notes Hyperplanning (lues dans la page Hyperplanning, voir src-tauri/src/hyperplanning)
// ---------------------------------------------------------------------------

/** Date seule `AAAA-MM-JJ` (`chrono::NaiveDate`). */
export type IsoDate = string;

/** Sorte de note : chiffrée, ou mention (« Abs », « Disp »…). */
export type HyperplanningMarkKind =
	| 'grade'
	| 'absent'
	| 'exempted'
	| 'notGraded'
	| 'unfit'
	| 'notReturned'
	| 'absentZero'
	| 'notReturnedZero'
	| 'congratulations'
	| 'other';

export interface HyperplanningGrade {
	/** Identifiant stable d'une lecture à l'autre. */
	id: string;
	subject: string;
	/** Intitulé du devoir, si renseigné. */
	description: string | null;
	period: string | null;
	date: IsoDate | null;
	kind: HyperplanningMarkKind;
	/** Valeur numérique (0 pour « Abs (0) ») ; `null` pour une mention. */
	value: number | null;
	/** Note telle qu'Hyperplanning l'affiche : « 15,50 », « Abs »… */
	displayValue: string;
	outOf: number | null;
	coefficient: number | null;
	classAverage: number | null;
	classMin: number | null;
	classMax: number | null;
	isBonus: boolean;
	isOptional: boolean;
}

export interface HyperplanningSubject {
	name: string;
	/** Couleur CSS `#rrggbb` de la matière dans Hyperplanning. */
	color: string | null;
	average: number | null;
	outOf: number | null;
	classAverage: number | null;
	classMin: number | null;
	classMax: number | null;
}

export interface HyperplanningReport {
	period: string | null;
	/** Les plus récentes d'abord. */
	grades: HyperplanningGrade[];
	/** Matières dans l'ordre d'Hyperplanning (vide sans moyennes). */
	subjects: HyperplanningSubject[];
	overallAverage: number | null;
	overallOutOf: number | null;
	overallClassAverage: number | null;
}

/** Résultat de la dernière lecture des notes Hyperplanning. */
export type HyperplanningStatus =
	'idle' | 'ok' | 'notConfigured' | 'signedOut' | 'unrecognized' | 'unavailable';

/** Réponse de `hyperplanning_grades` et charge utile de l'événement `hyperplanning-grades`. */
export interface HyperplanningGrades {
	status: HyperplanningStatus;
	/** Explication affichable quand `status` n'est ni `idle` ni `ok`. */
	message: string | null;
	/** Dernier relevé connu, même si la dernière lecture a échoué. */
	report: HyperplanningReport | null;
	/** Date de lecture de `report`. */
	fetchedAt: IsoDateTime | null;
}

// ---------------------------------------------------------------------------
// Calendrier
// ---------------------------------------------------------------------------

export type EventSource = 'moodle' | 'ical';

export interface CalendarEvent {
	id: string;
	source: EventSource;
	/** Abonnement iCal d'origine quand `source` vaut `ical`. */
	subscriptionId: string | null;
	title: string;
	description: string | null;
	location: string | null;
	start: IsoDateTime;
	end: IsoDateTime | null;
	allDay: boolean;
	color: string | null;
	url: string | null;
	courseId: number | null;
}

export interface IcalSubscription {
	id: string;
	name: string;
	url: string;
	color: string;
	enabled: boolean;
	lastSyncAt: IsoDateTime | null;
	lastError: string | null;
}

// ---------------------------------------------------------------------------
// Sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés)
// ---------------------------------------------------------------------------

/**
 * Identifiant d'un site intégré (miroir de `models::SiteId`) : celui d'un site préréglé ou
 * `custom-<identifiant aléatoire>` pour un site ajouté. Lettres minuscules, chiffres et `-`.
 */
export type SiteId = string;

/** Sites livrés avec l'application (miroir de `models::PRESET_SITES`). */
export type PresetSiteId = 'extranet' | 'hyperplanning' | 'mail' | 'teams' | 'onedrive';

/** Icône d'un site ajouté : nom d'icône Lucide (miroir de `models::SITE_ICONS`). */
export type SiteIcon =
	| 'globe'
	| 'link'
	| 'star'
	| 'book-open'
	| 'graduation-cap'
	| 'school'
	| 'library'
	| 'newspaper'
	| 'file-text'
	| 'folder'
	| 'calendar'
	| 'mail'
	| 'message-square'
	| 'users'
	| 'video'
	| 'briefcase'
	| 'building'
	| 'code'
	| 'cloud'
	| 'headset';

/** Site ajouté par l'utilisateur (miroir de `models::CustomSite`). */
export interface CustomSite {
	/** `custom-<identifiant aléatoire>`. */
	id: SiteId;
	/** 1 à 40 caractères. */
	name: string;
	/** Page d'accueil, en `https://`. */
	url: string;
	/** Nom d'icône ; une icône inconnue devient `globe` à l'enregistrement. */
	icon: string;
}

/**
 * Zone occupée par un site intégré, en pixels logiques (CSS) depuis le coin haut gauche de la
 * zone cliente de la fenêtre principale.
 */
export interface PortalBounds {
	x: number;
	y: number;
	width: number;
	height: number;
}

/** Charge utile de l'événement `portal-page-load`. */
export interface PortalPageLoad {
	site: SiteId;
	url: string;
	/** `true` au début du chargement, `false` à la fin. */
	loading: boolean;
}

/**
 * Messages non lus de Messagerie et Teams, lus dans leur page (miroir de `models::PortalUnread`,
 * voir `src-tauri/src/portal/unread.rs`) : charge utile de `portal-unread` et réponse de
 * `portal_unread_counts`.
 */
export interface PortalUnread {
	/** Nombre de non-lus par site ; un site sans non-lu (ou jamais lu) est absent. */
	counts: Partial<Record<SiteId, number>>;
	/** Somme des nombres (pastille de la barre des tâches). */
	total: number;
}

/**
 * Compte YNOV enregistré pour remplir la connexion `sso.ynov.com` des sites intégrés (miroir de
 * `models::YnovSsoStatus`). Le mot de passe n'est jamais renvoyé.
 */
export interface YnovSsoStatus {
	/** Adresse e-mail enregistrée, `null` sans compte. */
	email: string | null;
	/** `true` si un mot de passe est enregistré. */
	hasPassword: boolean;
}

// ---------------------------------------------------------------------------
// Réglages, synchronisation, mises à jour
// ---------------------------------------------------------------------------

export type Theme = 'system' | 'light' | 'dark';

/**
 * Couleur d'accent (boutons, liens, badges, anneau de focus) : une couleur de la DA v2, bleu par
 * défaut. Les couleurs retirées en 2.0 (cyan, rouge, ardoise, ancien violet) sont converties par
 * le backend au chargement des réglages.
 */
export type Accent = 'blue' | 'green' | 'turquoise' | 'indigo' | 'violet' | 'rose' | 'orange';

/** Taille du texte : échelle de la taille de police racine. */
export type TextSize = 'small' | 'normal' | 'large';

/** Densité : marges et espacements de l'interface. */
export type Density = 'comfortable' | 'compact';

export interface Settings {
	theme: Theme;
	accent: Accent;
	textSize: TextSize;
	density: Density;
	/** Ordre des rubriques principales de la barre latérale (routes de `MAIN_NAV` et des sites ajoutés). */
	sidebarOrder: string[];
	/** Rubriques principales masquées (Paramètres ne peut pas l'être, une reste visible). */
	hiddenNavItems: string[];
	/** Page ouverte au lancement ; `/` (Accueil) si elle est masquée ou inconnue. */
	startPage: string;
	launchAtStartup: boolean;
	closeToTray: boolean;
	/** Raccourci clavier global qui affiche ou masque la fenêtre (ex. `Ctrl+Alt+Y`) ; `null` = désactivé. */
	globalShortcut: string | null;
	/** URL de base de Moodle, sans `/` final. */
	moodleBaseUrl: string;
	/** URL de base de l'extranet, sans `/` final (page d'accueil du site intégré). */
	extranetBaseUrl: string;
	/** Adresse de la page Hyperplanning des notes ; `null` tant qu'elle n'est pas renseignée. */
	hyperplanningUrl: string | null;
	/**
	 * Adresses choisies pour Messagerie, Teams et OneDrive, par identifiant ; absente = adresse
	 * par défaut du site.
	 */
	siteUrls: Partial<Record<PresetSiteId, string>>;
	/** Sites ajoutés par l'utilisateur (20 au plus). */
	customSites: CustomSite[];
	/** Interrupteur général des notifications Windows (au-dessus de `notifications`). */
	notificationsEnabled: boolean;
	/** Notifications Windows par type et délais des rappels. */
	notifications: NotificationSettings;
	/** Intervalle de synchronisation en minutes (5 à 1440). */
	syncIntervalMinutes: number;
	/** Dossier de téléchargement ; `null` = dossier par défaut. */
	downloadDir: string | null;
	/**
	 * Assistant de configuration du premier lancement terminé (ou passé). Mis à `true` au
	 * chargement pour qui avait déjà une session Moodle ou un compte YNOV enregistré.
	 */
	onboardingCompleted: boolean;
}

/** Délais proposés pour le rappel avant un cours, en minutes (miroir de `settings::COURSE_REMINDER_MINUTES`). */
export type CourseReminderMinutes = 5 | 10 | 15 | 30;

/** Horizons proposés pour les rappels d'échéance, en heures : 24 h, 48 h, une semaine (miroir de `settings::DUE_REMINDER_HOURS`). */
export type DueReminderHours = 24 | 48 | 168;

/**
 * Notifications Windows par type (miroir de `settings::NotificationSettings`), sous
 * l'interrupteur général `Settings.notificationsEnabled`. Par défaut : tout activé, rappel 15 min
 * avant un cours, échéances à moins de 24 h.
 */
export interface NotificationSettings {
	/** Rappel avant un cours (événement horaire avec un lieu). */
	courses: boolean;
	/** Devoirs Moodle à rendre bientôt. */
	deadlines: boolean;
	/** Nouvelles notes Moodle (ou notes modifiées). */
	grades: boolean;
	/** Nouvelles notifications Moodle. */
	moodle: boolean;
	courseReminderMinutes: CourseReminderMinutes;
	dueReminderHours: DueReminderHours;
}

/** État du raccourci global (miroir de `models::ShortcutStatus`) : `error` explique, en français, pourquoi Windows ne l'a pas accepté. */
export interface ShortcutStatus {
	registered: boolean;
	error: string | null;
}

export type SyncState = 'idle' | 'running' | 'success' | 'error';

export interface SyncStatus {
	state: SyncState;
	startedAt: IsoDateTime | null;
	finishedAt: IsoDateTime | null;
	itemsTotal: number;
	itemsDone: number;
	message: string | null;
}

/** Charge utile de l'événement `sync-progress` (miroir de `models::SyncProgress`). */
export interface SyncProgress {
	courseId: number;
	status: SyncStatus;
	/** Fichier en cours de téléchargement, s'il y en a un. */
	currentFile: string | null;
}

export interface UpdateInfo {
	available: boolean;
	currentVersion: string;
	version: string | null;
	notes: string | null;
	/** Date de publication (ISO 8601), si fournie. */
	date: string | null;
}

export interface UpdateProgress {
	/** Octets téléchargés. */
	downloaded: number;
	/** Taille totale en octets, si connue. */
	total: number | null;
}
