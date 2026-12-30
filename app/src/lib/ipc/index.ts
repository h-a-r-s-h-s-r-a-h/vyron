// Typed access to the core. This folder is the only place that may call `invoke`.
export { appInfo, updateCheck, updateInstall } from './app';
export type { AppInfo, AppUpdate } from './app';
export { IpcError, toIpcError } from './errors';
export type { IpcErrorShape } from './errors';
export { appCall, onCoreEvent, serverCall } from './core';
export * from './dialogs';
export { openAdminer, openLink } from './open';
export { HERE, Stream } from './stream';
export type { StreamEnd, StreamRequest } from './stream';
export { onFileDrop } from './drop';
export type { FileDrop } from './drop';
export * from './settings';
export type * from './types';
export * from './vault';
export * from './window';
