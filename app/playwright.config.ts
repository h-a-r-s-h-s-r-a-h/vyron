import { defineConfig } from '@playwright/test';

// Interface tests run in a browser with a pretend backend; no server and no desktop shell needed.
const PORT = 1422;

export default defineConfig({
  testDir: './e2e',
  outputDir: './test-results',
  fullyParallel: true,
  forbidOnly: Boolean(process.env['CI']),
  // The build machines are slow, and compile at the same time.
  ...(process.env['CI'] ? { timeout: 90_000, expect: { timeout: 20_000 } } : {}),
  reporter: 'list',
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    // Set VYRON_BROWSER_CHANNEL=chrome to use an installed browser instead of a downloaded one.
    ...(process.env['VYRON_BROWSER_CHANNEL']
      ? { channel: process.env['VYRON_BROWSER_CHANNEL'] }
      : {}),
  },
  webServer: {
    command: `pnpm exec vite --port ${PORT}`,
    url: `http://127.0.0.1:${PORT}`,
    env: { VITE_IPC_MOCK: '1' },
    reuseExistingServer: false,
  },
});
