import type { FilePane } from '$lib/stores/files.svelte';

const START_AFTER_PX = 6;

/** The folder that takes what is dropped at this point of the window. */
export function dropFolderAt(x: number, y: number): string | undefined {
  const target = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-drop-path]');
  return target?.dataset['dropPath'];
}

/**
 * Moving entries by dragging them onto a folder. Uses pointer events, because the drag events
 * of the page do not work on Windows while the window accepts files of the desktop.
 */
export function startDrag(event: PointerEvent, pane: FilePane, paths: () => string[]): void {
  if (event.button !== 0) return;
  const { clientX, clientY } = event;
  let dragging = false;

  const move = (next: PointerEvent) => {
    if (!dragging && Math.hypot(next.clientX - clientX, next.clientY - clientY) < START_AFTER_PX)
      return;
    dragging = true;
    const folder = dropFolderAt(next.clientX, next.clientY);
    pane.dropTarget = folder !== undefined && !paths().includes(folder) ? folder : undefined;
  };
  const stop = () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', drop);
    window.removeEventListener('keydown', cancel, true);
    pane.dropTarget = undefined;
  };
  const drop = (end: PointerEvent) => {
    const target = pane.dropTarget;
    stop();
    if (!dragging) return;
    // The click that ends a drag must not also select.
    window.addEventListener('click', (click) => click.stopPropagation(), {
      capture: true,
      once: true,
    });
    if (target !== undefined) void pane.transfer(paths(), target, !(end.ctrlKey || end.altKey));
  };
  const cancel = (key: KeyboardEvent) => {
    if (key.key === 'Escape') stop();
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', drop);
  window.addEventListener('keydown', cancel, true);
}
