import { open } from '@tauri-apps/plugin-dialog';

/** Asks for one file of this computer. Resolves to null when the user cancels. */
export const pickFile = (title: string) => open({ title, multiple: false, directory: false });
