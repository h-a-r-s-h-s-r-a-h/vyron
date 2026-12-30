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

export interface TableColumn<Row> {
  key: string;
  label: string;
  /** A track of a CSS grid: `80px`, `minmax(160px, 1fr)`. */
  width: string;
  /** What to sort by; a column without it cannot be sorted. Numbers start with the largest. */
  sort?: (row: Row) => string | number;
  numeric?: boolean;
  /** Left out when the table is narrower than this many pixels. */
  from?: number;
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
