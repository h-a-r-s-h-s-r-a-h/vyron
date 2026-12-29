import './lib/design/base.css';

import { mount } from 'svelte';

import App from './App.svelte';

// In a plain browser (interface tests, design work) a pretend backend answers instead of the core.
if (import.meta.env.VITE_IPC_MOCK === '1') {
  const { installMockBackend } = await import('./lib/ipc/mock');
  installMockBackend();
}

const target = document.getElementById('app');
if (!target) throw new Error('The page has no #app element.');

mount(App, { target });
