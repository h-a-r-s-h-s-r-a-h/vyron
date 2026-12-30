// Types and small helpers shared by base components. They live outside the .svelte files
// because plain TypeScript cannot see named exports of a component.
import type { Component } from 'svelte';

export type ConnectionState =
  'disconnected' | 'connecting' | 'connected' | 'reconnecting' | 'failed';

const CONNECTION_LABELS: Record<ConnectionState, string> = {
  disconnected: 'Disconnected',
  connecting: 'Connecting',
  connected: 'Connected',
  reconnecting: 'Reconnecting',
  failed: 'Connection failed',
};

export function connectionLabel(state: ConnectionState): string {
  return CONNECTION_LABELS[state];
}

export interface TabItem<Id extends string> {
  id: Id;
  label: string;
  icon?: Component<{ size?: number | string }>;
  /** Small number after the label (running transfers, unread lines). */
  count?: number;
}

export interface MenuItem {
  label: string;
  run: () => void;
  shortcut?: string;
  disabled?: boolean;
  danger?: boolean;
  /** Draws a line above this item. */
  separator?: boolean;
}
