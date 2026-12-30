import { type Server, type Settings, settingsGet } from '$lib/ipc';

/** The saved preferences, for every part that reads them. The settings screen changes them. */
class SettingsStore {
  current = $state<Settings>();

  async load(): Promise<void> {
    try {
      this.current = await settingsGet();
    } catch {
      // Without them everything uses its default.
    }
  }

  /** What has to be typed before something destructive; undefined when a click is enough. */
  typedConfirmation(server: Server): string | undefined {
    const strict = this.current?.confirmations === 'strict';
    return server.production || strict ? server.name : undefined;
  }
}

export const preferences = new SettingsStore();
