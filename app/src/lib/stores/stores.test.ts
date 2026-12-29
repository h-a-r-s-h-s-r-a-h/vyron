import { afterEach, describe, expect, it, vi } from 'vitest';

import { commands } from './commands.svelte';
import { DOCK_MIN_HEIGHT, layout } from './layout.svelte';

describe('commands', () => {
  let undo = () => {};
  afterEach(() => undo());

  it('ranks title matches first and needs every word', () => {
    const run = vi.fn();
    undo = commands.register([
      { id: 'a', title: 'Go to settings', group: 'Go to', run },
      { id: 'b', title: 'Settings export', group: 'General', run },
      { id: 'c', title: 'Show dock', group: 'View', keywords: 'terminal', run },
    ]);
    expect(commands.search('settings').map((command) => command.id)).toEqual(['b', 'a']);
    expect(commands.search('terminal dock').map((command) => command.id)).toEqual(['c']);
    expect(commands.search('settings nothing')).toHaveLength(0);
  });

  it('can be removed again', () => {
    const before = commands.all.length;
    commands.register([{ id: 'x', title: 'X', group: 'X', run: () => {} }])();
    expect(commands.all).toHaveLength(before);
  });
});

describe('dock height', () => {
  it('stays between the minimum and 70% of the window', () => {
    layout.resizeDock(10, 1000);
    expect(layout.dockHeight).toBe(DOCK_MIN_HEIGHT);
    layout.resizeDock(5000, 1000);
    expect(layout.dockHeight).toBe(700);
  });
});
