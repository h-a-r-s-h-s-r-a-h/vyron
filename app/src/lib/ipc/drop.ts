import { getCurrentWebview } from '@tauri-apps/api/webview';

export type FileDrop =
  | { type: 'over'; x: number; y: number }
  | { type: 'drop'; x: number; y: number; paths: string[] }
  | { type: 'leave' };

/** Files of the desktop dragged over the window. The core reads them; the page sees only paths. */
export function onFileDrop(callback: (drop: FileDrop) => void): () => void {
  const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === 'leave') return callback({ type: 'leave' });
    // The system reports physical pixels.
    const x = payload.position.x / window.devicePixelRatio;
    const y = payload.position.y / window.devicePixelRatio;
    if (payload.type === 'drop') callback({ type: 'drop', x, y, paths: payload.paths });
    else callback({ type: 'over', x, y });
  });
  return () => void stop.then((unlisten) => unlisten());
}
