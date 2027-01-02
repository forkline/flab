import { defineConfig } from '@playwright/test'

const port = Number(process.env.PORT ?? 5190)

/** What has to hold for whoever serves the page and the tools: Vite here, and `flab serve`. */
const both = /(isolation|stuck|wide)\.spec\.ts/
const core = [/core\/.*\.spec\.ts/, both]

/** The full browser. The default headless shell is a different build with other defaults. */
const chromium = { channel: 'chromium' }

/**
 * As the desktop app: WebKit as it says who it is on Linux, with what the app adds. Without that,
 * the page warns about a browser above everything, and the app has no such warning.
 */
export const webkit = {
  browserName: 'webkit' as const,
  userAgent:
    'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 ' +
    'Safari/605.1.15 FlabApp/0.0.0',
}

export default defineConfig({
  testDir: 'tests',
  globalSetup: './tests/programs.ts',
  forbidOnly: !!process.env.CI,
  // On GitHub only, a test that fails is tried once more, and one that passes then is said there.
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['dot'], ['./tests/passed-again.ts']] : 'list',
  fullyParallel: true,
  // Room for a busy computer. They say nothing about speed: a test that is about speed, or that
  // tries something again, gives its own time.
  timeout: 90_000,
  expect: { timeout: 20_000 },
  use: {
    baseURL: `http://localhost:${port}`,
    viewport: { width: 1360, height: 820 },
  },
  projects: [
    { name: 'sample', testIgnore: /core\//, use: chromium },
    { name: 'core', testMatch: core, metadata: { core: true }, use: chromium },
    ...(process.env.FLAB_WEBKIT
      ? [
          {
            name: 'webkit',
            testMatch: core,
            metadata: { core: true },
            use: webkit,
          },
        ]
      : []),
    // Only what is different there: it can't keep a tool offline, and lets it take the keyboard.
    ...(process.env.FLAB_FIREFOX
      ? [
          {
            name: 'firefox',
            testMatch: [
              /core\/(early-yes|previews|preview-tricks|local-page|point)\.spec\.ts/,
              /isolation\.spec\.ts/,
            ],
            metadata: { core: true },
            use: { browserName: 'firefox' as const },
          },
        ]
      : []),
  ],
  webServer: {
    command: 'pnpm --filter @forkline/flab-shell preview',
    port,
    env: { PORT: String(port), FLAB_TOOLS: `${import.meta.dirname}/tests/tools` },
  },
})
