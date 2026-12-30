/**
 * Everything the user can do without a mouse is a command: it appears in the command palette
 * and, when it has a shortcut, in the shortcuts sheet. Features register their commands here.
 */
import { untrack } from 'svelte';

import { matchesShortcut } from '$lib/design';
import { isTyped } from '$lib/terminal-focus';

export interface Command {
  /** Stable name, e.g. "view.accounts". */
  id: string;
  /** What the palette shows: a verb phrase in sentence case. */
  title: string;
  /** Heading the command is listed under. */
  group: string;
  /** Neutral form, e.g. "mod+k". */
  shortcut?: string;
  /** Extra words the palette search should match. */
  keywords?: string;
  run: () => void;
}

class Commands {
  #items = $state<Command[]>([]);

  get all(): readonly Command[] {
    return this.#items;
  }

  /**
   * Adds commands and returns a function that removes them again. Made to be called inside
   * `$effect`: the current list is read untracked, or the effect would trigger itself forever.
   */
  register(commands: Command[]): () => void {
    const ids = new Set(commands.map((command) => command.id));
    this.#items = [
      ...untrack(() => this.#items).filter((command) => !ids.has(command.id)),
      ...commands,
    ];
    return () => {
      this.#items = untrack(() => this.#items).filter((command) => !ids.has(command.id));
    };
  }

  /** Runs the command whose shortcut matches the key event. Returns whether one ran. */
  handleKey(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || isTyped(event)) return false;
    const command = this.#items.find(
      (item) => item.shortcut && matchesShortcut(event, item.shortcut),
    );
    if (!command) return false;
    event.preventDefault();
    command.run();
    return true;
  }

  /**
   * Commands matching a search text, best first. Every word typed must appear in the title,
   * group or keywords; matches at the start of the title rank highest.
   */
  search(text: string): Command[] {
    const words = text.toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length === 0) return [...this.#items];
    const scored: { command: Command; score: number }[] = [];
    for (const command of this.#items) {
      const title = command.title.toLowerCase();
      const haystack = `${title} ${command.group.toLowerCase()} ${command.keywords?.toLowerCase() ?? ''}`;
      if (!words.every((word) => haystack.includes(word))) continue;
      let score = 0;
      for (const word of words) {
        if (title.startsWith(word)) score += 3;
        else if (title.includes(` ${word}`)) score += 2;
        else if (title.includes(word)) score += 1;
      }
      scored.push({ command, score });
    }
    return scored.sort((a, b) => b.score - a.score).map((entry) => entry.command);
  }
}

export const commands = new Commands();
