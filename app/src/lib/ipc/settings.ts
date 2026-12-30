import { call } from './call';
import type { AlertRule } from './types';

export interface Settings {
  terminal_font: string;
  terminal_font_size: number;
  scrollback: number;
  paste_preview: boolean;
  bell_notifications: boolean;
  notification_names: boolean;
  editor_font_size: number;
  editor_word_wrap: boolean;
  metrics_interval: number;
  fleet_interval: number;
  alerts: AlertRule[];
  pull_mode: 'fast_forward' | 'rebase';
  check_git_accounts: boolean;
  keep_run_output: number;
  use_trash: boolean;
  confirmations: 'standard' | 'strict';
  auto_lock_minutes: number;
  lock_on_sleep: boolean;
  verify_transfers: boolean;
  transfer_exclude: string[];
  /** The first steps are still shown. */
  tour: boolean;
}

export const settingsGet = () => call<Settings>('settings_get');
export const settingsSet = (settings: Settings) => call<null>('settings_set', { settings });
