import type { AuthService } from '#lib/api/types.js';
import { describeError } from '#lib/utils/errors.js';

export type ToastVariant = 'info' | 'success' | 'warning' | 'error';

export interface ToastAction {
	label: string;
	run: () => void;
}

export interface Toast {
	id: number;
	variant: ToastVariant;
	title: string;
	message: string | null;
	action: ToastAction | null;
}

interface ToastOptions {
	message?: string | null;
	action?: ToastAction | null;
	/** Durée d'affichage en ms ; `0` = jusqu'à fermeture manuelle. */
	duration?: number;
}

const DEFAULT_DURATION: Record<ToastVariant, number> = {
	info: 4500,
	success: 4000,
	warning: 6000,
	error: 7000
};

/** Notifications éphémères affichées en bas à droite (voir `Toaster.svelte`). */
class ToastStore {
	items = $state<Toast[]>([]);

	#nextId = 1;
	#timers = new Map<number, ReturnType<typeof setTimeout>>();

	show(variant: ToastVariant, title: string, options: ToastOptions = {}): number {
		const id = this.#nextId++;
		const toast: Toast = {
			id,
			variant,
			title,
			message: options.message ?? null,
			action: options.action ?? null
		};
		// Au plus 4 notifications à l'écran : les plus anciennes partent.
		this.items = [...this.items, toast].slice(-4);
		const duration = options.duration ?? DEFAULT_DURATION[variant];
		if (duration > 0)
			this.#timers.set(
				id,
				setTimeout(() => this.dismiss(id), duration)
			);
		return id;
	}

	info(title: string, options?: ToastOptions): number {
		return this.show('info', title, options);
	}

	success(title: string, options?: ToastOptions): number {
		return this.show('success', title, options);
	}

	warning(title: string, options?: ToastOptions): number {
		return this.show('warning', title, options);
	}

	/** Affiche une erreur : `error` peut être une `ApiError` ou n'importe quel rejet. */
	error(title: string, error?: unknown, service?: AuthService): number {
		const message = error === undefined ? null : describeError(error, service).message;
		return this.show('error', title, { message });
	}

	dismiss(id: number): void {
		const timer = this.#timers.get(id);
		if (timer) clearTimeout(timer);
		this.#timers.delete(id);
		this.items = this.items.filter((toast) => toast.id !== id);
	}

	/** Suspend la fermeture automatique (survol, focus). */
	pause(id: number): void {
		const timer = this.#timers.get(id);
		if (timer) clearTimeout(timer);
		this.#timers.delete(id);
	}

	resume(id: number, delay = 3000): void {
		if (this.#timers.has(id) || !this.items.some((toast) => toast.id === id)) return;
		this.#timers.set(
			id,
			setTimeout(() => this.dismiss(id), delay)
		);
	}
}

export const toast = new ToastStore();
