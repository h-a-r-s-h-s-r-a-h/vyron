/** Whether a key belongs to a terminal: there, Ctrl+K and others have a meaning in the shell. */
export function isTyped(event: KeyboardEvent): boolean {
  const inside = event.target instanceof Element && event.target.closest('.xterm') !== null;
  // Command keys, and Ctrl with Shift, mean nothing to a shell.
  return inside && !event.metaKey && !event.shiftKey && event.key !== '`';
}
