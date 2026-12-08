import { ApiError, toApiError } from '#lib/api/index.js';
import type { AppErrorKind, AuthService } from '#lib/api/types.js';

/** Présentation d'une erreur pour l'utilisateur. */
export interface ErrorView {
	kind: AppErrorKind;
	title: string;
	message: string;
	/** `true` si « Réessayer » a un sens. */
	retryable: boolean;
}

export const SERVICE_NAMES: Record<AuthService, string> = {
	moodle: 'Moodle',
	extranet: "l'extranet"
};

/** Convertit n'importe quelle erreur en `ApiError` (commande inconnue si non précisée). */
export function asApiError(error: unknown, command = 'interface'): ApiError {
	return toApiError(command, error);
}

/** Titre et message en français pour une erreur, selon son `kind`. */
export function describeError(error: unknown, service?: AuthService): ErrorView {
	const api = asApiError(error);
	const name = service ? SERVICE_NAMES[service] : 'le service';
	switch (api.kind) {
		case 'notImplemented':
			return {
				kind: api.kind,
				title: 'Bientôt disponible',
				message:
					"Cette fonctionnalité n'est pas encore prise en charge par cette version de Ynov Desktop.",
				retryable: false
			};
		case 'notAuthenticated':
			return {
				kind: api.kind,
				title: 'Connexion requise',
				message: `Votre session a expiré ou n'est pas ouverte : connectez-vous à ${name} pour continuer.`,
				retryable: false
			};
		case 'network':
			return {
				kind: api.kind,
				title: 'Connexion impossible',
				message: api.message || 'Vérifiez votre connexion à Internet puis réessayez.',
				retryable: true
			};
		case 'invalidInput':
			return {
				kind: api.kind,
				title: 'Saisie invalide',
				message: api.message,
				retryable: false
			};
		default:
			return {
				kind: api.kind,
				title: 'Une erreur est survenue',
				message: api.message || 'Erreur inconnue.',
				retryable: true
			};
	}
}
