/** Whether a key belongs to a terminal: there, Ctrl+K and others have a meaning in the shell. */
export function isTyped(event: KeyboardEvent): boolean {
  // A plain key, such as “?”, belongs to whatever takes text.
  const plain = !event.ctrlKey && !event.metaKey && !event.altKey && event.key.length === 1;
  if (
    plain &&
    event.target instanceof Element &&
    event.target.closest('input, textarea, select, [contenteditable="true"], .xterm')
  )
    return true;
  const inside = event.target instanceof Element && event.target.closest('.xterm') !== null;
  // Command keys, and Ctrl with Shift, mean nothing to a shell.
  return inside && !event.metaKey && !event.shiftKey && event.key !== '`';
}
