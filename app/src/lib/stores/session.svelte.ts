import { toasts } from '$lib/design';
import {
  type IpcError,
  onVaultLocked,
  toIpcError,
  userInput,
  vaultCreate,
  vaultLock,
  vaultStatus,
  vaultUnlock,
  type VaultStatus,
} from '$lib/ipc';

/** At most one "the user is active" message to the core in this time. */
const INPUT_EVERY_MS = 10_000;

/** Whether the vault is open, and the actions that change it. */
class Session {
  status = $state<VaultStatus | 'starting'>('starting');
  appLock = $state(false);
  /** Set when the vault cannot be opened and a password would not help. */
  failure = $state<IpcError>();
  #lastInput = 0;

  /** Reads the state; a vault whose key is in the keychain is opened without a question. */
  async start(): Promise<void> {
    this.failure = undefined;
    this.status = 'starting';
    try {
      const info = await vaultStatus();
      this.appLock = info.app_lock;
      if (info.status === 'closed') await this.unlock();
      else this.status = info.status;
    } catch (thrown) {
      this.failure = toIpcError(thrown);
    }
  }

  /** Throws an IpcError when there is no keychain and no password was given. */
  async create(password?: string): Promise<void> {
    await vaultCreate(password);
    this.appLock = password !== undefined;
    this.status = 'open';
  }

  async unlock(password?: string): Promise<void> {
    const recovered = await vaultUnlock(password);
    this.status = 'open';
    if (recovered) {
      toasts.warn('The vault file was damaged. Its backup was restored.', {
        hint: 'Your most recent change may be missing.',
      });
    }
  }

  async lock(): Promise<void> {
    try {
      await vaultLock();
      this.status = 'locked';
    } catch (thrown) {
      toasts.error(toIpcError(thrown).message);
    }
  }

  /** Follows locks made by the core. Returns the function that stops it. */
  watch(): () => void {
    return onVaultLocked(() => (this.status = 'locked'));
  }

  input(): void {
    if (!this.appLock || this.status !== 'open') return;
    const now = Date.now();
    if (now - this.#lastInput < INPUT_EVERY_MS) return;
    this.#lastInput = now;
    void userInput();
  }
}

export const session = new Session();
