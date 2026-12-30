/**
 * Keyboard shortcuts are written once in a neutral form ("mod+k", "mod+`", "shift+delete")
 * and shown the way each system writes them. "mod" is Command on macOS and Ctrl elsewhere.
 */

export function isMac(): boolean {
  if (typeof navigator === 'undefined') return false;
  return /mac/i.test(navigator.platform) || /mac os x/i.test(navigator.userAgent);
}

const NAMES: Record<string, { mac: string; other: string }> = {
  mod: { mac: '⌘', other: 'Ctrl' },
  ctrl: { mac: '⌃', other: 'Ctrl' },
  alt: { mac: '⌥', other: 'Alt' },
  shift: { mac: '⇧', other: 'Shift' },
  tab: { mac: '⇥', other: 'Tab' },
  enter: { mac: '↩', other: 'Enter' },
  escape: { mac: 'Esc', other: 'Esc' },
  delete: { mac: '⌫', other: 'Del' },
  up: { mac: '↑', other: '↑' },
  down: { mac: '↓', other: '↓' },
};

/** The keys of a shortcut, ready to show one per key cap. */
export function shortcutKeys(shortcut: string, mac: boolean = isMac()): string[] {
  return shortcut.split('+').map((part) => {
    const name = NAMES[part.toLowerCase()];
    if (name) return mac ? name.mac : name.other;
    return part.length === 1 ? part.toUpperCase() : part;
  });
}

/** One string for tooltips and screen readers, e.g. "Ctrl+K". */
export function shortcutText(shortcut: string, mac: boolean = isMac()): string {
  return shortcutKeys(shortcut, mac).join(mac ? '' : '+');
}

/** Whether a key event matches a shortcut written in the neutral form. */
export function matchesShortcut(
  event: KeyboardEvent,
  shortcut: string,
  mac: boolean = isMac(),
): boolean {
  const parts = shortcut.toLowerCase().split('+');
  const key = parts[parts.length - 1] ?? '';
  const wantMod = parts.includes('mod');
  const wantCtrl = parts.includes('ctrl') || (wantMod && !mac);
  const wantMeta = wantMod && mac;
  const wantShift = parts.includes('shift');
  const wantAlt = parts.includes('alt');
  if (event.ctrlKey !== wantCtrl || event.metaKey !== wantMeta) return false;
  if (event.altKey !== wantAlt) return false;
  // Shift is part of producing characters such as "?", so only compare it for named keys and letters.
  const pressed = event.key.toLowerCase();
  if (key.length > 1 || /[a-z0-9]/.test(key)) {
    if (event.shiftKey !== wantShift) return false;
  }
  return pressed === key;
}
