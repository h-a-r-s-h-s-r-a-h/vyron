import { toasts } from '$lib/design';

/**
 * Temporary: tells the user that a control exists but its feature is not built yet.
 * Every call is removed by the milestone that builds the feature; the final check of the
 * project fails while any call remains (see docs/PROGRESS.md).
 */
export function notBuiltYet(what: string): void {
  toasts.info(`${what} is not available in this build yet.`);
}
