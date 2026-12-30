import { open, save } from '@tauri-apps/plugin-dialog';

/** Asks for one file of this computer. Resolves to null when the user cancels. */
export const pickFile = (title: string) => open({ title, multiple: false, directory: false });

export const pickFiles = async (title: string) =>
  (await open({ title, multiple: true, directory: false })) ?? [];

export const pickFolder = (title: string) => open({ title, multiple: false, directory: true });

/** Asks where to save something. The system asks before replacing a file. */
export const pickSavePath = (title: string, name: string) => save({ title, defaultPath: name });
