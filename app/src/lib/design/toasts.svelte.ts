/**
 * Short messages about the result of an action. Success and information disappear by
 * themselves; warnings and errors stay until dismissed so they cannot be missed.
 */

export type ToastTone = 'info' | 'ok' | 'warn' | 'error';

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  tone: ToastTone;
  message: string;
  /** What the user can do about it. */
  hint?: string;
  action?: ToastAction;
}

export interface ToastOptions {
  hint?: string;
  action?: ToastAction;
  /** Milliseconds before it disappears. 0 keeps it until dismissed. */
  duration?: number;
}

const DEFAULT_DURATION_MS = 5000;
const MAX_VISIBLE = 4;

class Toasts {
  items = $state<Toast[]>([]);
  #nextId = 1;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();

  show(tone: ToastTone, message: string, options: ToastOptions = {}): number {
    const id = this.#nextId++;
    const toast: Toast = { id, tone, message };
    if (options.hint !== undefined) toast.hint = options.hint;
    if (options.action !== undefined) toast.action = options.action;
    this.items = [...this.items, toast].slice(-MAX_VISIBLE);

    const sticky = tone === 'warn' || tone === 'error';
    const duration = options.duration ?? (sticky ? 0 : DEFAULT_DURATION_MS);
    if (duration > 0) {
      this.#timers.set(
        id,
        setTimeout(() => this.dismiss(id), duration),
      );
    }
    return id;
  }

  info = (message: string, options?: ToastOptions) => this.show('info', message, options);
  ok = (message: string, options?: ToastOptions) => this.show('ok', message, options);
  warn = (message: string, options?: ToastOptions) => this.show('warn', message, options);
  error = (message: string, options?: ToastOptions) => this.show('error', message, options);

  dismiss(id: number): void {
    clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
    this.items = this.items.filter((toast) => toast.id !== id);
  }

  clear(): void {
    for (const timer of this.#timers.values()) clearTimeout(timer);
    this.#timers.clear();
    this.items = [];
  }
}

export const toasts = new Toasts();
