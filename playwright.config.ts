import { defineConfig } from '@playwright/test';
// @ts-expect-error The options are shared with a Node ESM script.
import { contextOptions, launchOptions } from './scripts/browser-options.mjs';

const port = Number(process.env.FORGE_BROWSER_PORT ?? 4187);

// Runs against a fixture build of examples/workbench. `npm run test:browser` builds the
// library first, because the example imports it from dist/.
export default defineConfig({
  testDir: './tests/browser',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  // Software WebGL is the bottleneck, so more workers than this only slow each other down.
  workers: process.env.CI ? 2 : 4,
  // A test that needs a retry is not deterministic; fix it instead.
  retries: 0,
  timeout: 60_000,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: {
    ...contextOptions,
    baseURL: `http://127.0.0.1:${port}/`,
    launchOptions,
    viewport: { width: 1280, height: 800 },
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
  },
  webServer: {
    command: `npm run preview:fixture -- --port ${port} --strictPort`,
    cwd: 'examples/workbench',
    url: `http://127.0.0.1:${port}/`,
    reuseExistingServer: false,
    timeout: 60_000,
  },
});
