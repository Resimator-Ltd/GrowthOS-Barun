import { defineConfig, devices } from '@playwright/test';

declare const process: { env: Record<string, string | undefined> };

const { CI, GROWTHOS_CHROMIUM } = process.env;

export default defineConfig({
  testDir: 'e2e',
  // A test that needs a second try is a fault to find, so there is none.
  retries: 0,
  forbidOnly: CI !== undefined,
  reporter: 'list',
  use: {
    ...devices['Desktop Chrome'],
    baseURL: 'http://localhost:5173',
    // The width of the frames.
    viewport: { width: 1440, height: 900 },
    // For a machine that has a browser already.
    ...(GROWTHOS_CHROMIUM && { launchOptions: { executablePath: GROWTHOS_CHROMIUM } }),
  },
  webServer: {
    command: '../scripts/dev.sh',
    // Through the page's own address, so both the page and the api are up.
    url: 'http://localhost:5173/api/v1/health',
    reuseExistingServer: CI === undefined,
    gracefulShutdown: { signal: 'SIGTERM', timeout: 10_000 },
    timeout: 120_000,
  },
});
