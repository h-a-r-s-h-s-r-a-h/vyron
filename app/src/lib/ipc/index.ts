// Typed access to the core. This folder is the only place that may call `invoke`.
export { appInfo } from './app';
export type { AppInfo } from './app';
export { IpcError, toIpcError } from './errors';
export type { IpcErrorShape } from './errors';
export * from './settings';
export * from './vault';
