import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from '@tauri-apps/plugin-notification';

/** Calls back before the window closes. Return false to keep it open. */
export function onWindowClose(mayClose: () => boolean): () => void {
  const stop = getCurrentWindow().onCloseRequested((event) => {
    if (!mayClose()) event.preventDefault();
  });
  return () => void stop.then((unlisten) => unlisten());
}

/** Closes the window without asking again. */
export const closeWindow = () => getCurrentWindow().destroy();

/** Tells the user through the system, but only while they are looking at something else. */
export async function notifyInBackground(title: string, body: string): Promise<void> {
  if (document.hasFocus()) return;
  try {
    if ((await isPermissionGranted()) || (await requestPermission()) === 'granted')
      sendNotification({ title, body });
  } catch {
    // The result is in the window as well.
  }
}
