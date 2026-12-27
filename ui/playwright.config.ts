import { defineConfig } from '@playwright/test'

const port = Number(process.env.PORT ?? 5190)

/** What has to hold for whoever serves the page and the tools: Vite here, and `flab serve`. */
const both = /(isolation|stuck|wide)\.spec\.ts/

export default defineConfig({
  testDir: 'tests',
  globalSetup: './tests/programs.ts',
  forbidOnly: !!process.env.CI,
  fullyParallel: true,
  // Room for a busy computer. They say nothing about speed: a test that is about speed, or that
  // tries something again, gives its own time.
  timeout: 90_000,
  expect: { timeout: 20_000 },
  use: {
    baseURL: `http://localhost:${port}`,
    // The full browser. The default headless shell is a different build with other defaults.
    channel: 'chromium',
    viewport: { width: 1360, height: 820 },
  },
  projects: [
    { name: 'sample', testIgnore: /core\// },
    { name: 'core', testMatch: [/core\/.*\.spec\.ts/, both], metadata: { core: true } },
  ],
  webServer: {
    command: 'pnpm --filter @forkline/flab-shell preview',
    port,
    env: { PORT: String(port), FLAB_TOOLS: `${import.meta.dirname}/tests/tools` },
  },
})
