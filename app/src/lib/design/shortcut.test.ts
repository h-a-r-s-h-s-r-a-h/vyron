import { describe, expect, it } from 'vitest';

import { matchesShortcut, shortcutText } from './shortcut';

const key = (init: KeyboardEventInit) => new KeyboardEvent('keydown', init);

describe('shortcuts', () => {
  it('are written the way each system writes them', () => {
    expect(shortcutText('mod+k', false)).toBe('Ctrl+K');
    expect(shortcutText('mod+k', true)).toBe('⌘K');
    expect(shortcutText('shift+delete', false)).toBe('Shift+Del');
  });

  it('use Ctrl on Linux and Windows and Command on macOS', () => {
    expect(matchesShortcut(key({ key: 'k', ctrlKey: true }), 'mod+k', false)).toBe(true);
    expect(matchesShortcut(key({ key: 'k', metaKey: true }), 'mod+k', false)).toBe(false);
    expect(matchesShortcut(key({ key: 'k', metaKey: true }), 'mod+k', true)).toBe(true);
    expect(matchesShortcut(key({ key: 'k', ctrlKey: true }), 'mod+k', true)).toBe(false);
  });

  it('do not fire with extra modifiers', () => {
    const event = key({ key: 'K', ctrlKey: true, shiftKey: true });
    expect(matchesShortcut(event, 'mod+k', false)).toBe(false);
  });

  it('ignore Shift for characters that need it', () => {
    expect(matchesShortcut(key({ key: '?', shiftKey: true }), '?', false)).toBe(true);
  });
});
