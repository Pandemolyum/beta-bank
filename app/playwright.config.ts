import { defineConfig, devices } from '@playwright/test';

const host = '127.0.0.1';
const port = 4300;
const baseURL = `http://${host}:${port}`;

/** Checks the existing production build. Run `npm run build` first. */
export default defineConfig({
  testDir: 'e2e',
  forbidOnly: !!process.env['CI'],
  // No retries, so that an unreliable test is noticed.
  retries: 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: { baseURL },
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        // Another Chromium, such as the oldest version that the app supports. See README.md.
        launchOptions: { executablePath: process.env['E2E_CHROMIUM'] || undefined },
      },
    },
  ],
  webServer: {
    // Don't add --single: it answers with index.html instead of 404, which hides a missing .wasm file.
    command: `sirv dist/app/browser --host ${host} --port ${port}`,
    url: baseURL,
    // Never test an old server.
    reuseExistingServer: false,
  },
});
