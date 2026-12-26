import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig, searchForWorkspaceRoot } from 'vite'
import { passOn } from './server/proxy.ts'
import { themes } from './server/themes.ts'
import { serveTools } from './server/tools.ts'
import { own, workspaces } from './server/workspaces.ts'

const port = Number(process.env.PORT ?? 5180)
/** Where `flab serve` is, for development. */
const flab = process.env.FLAB_URL ?? 'http://localhost:7373'
// Extra folders of tools, separated by ":". The tests use it.
const extra = process.env.FLAB_TOOLS?.split(':') ?? []

// The mode `sample` has made-up data. It has a folder of its own, so it never gets into `flab`.
export default defineConfig(({ mode, command }) => ({
  plugins: [
    svelte({ configFile: false }),
    themes(),
    workspaces(),
    passOn(flab),
    serveTools([`${import.meta.dirname}/../tools`, ...extra]),
  ],
  // Flab proves that it is on its own port, which only here isn't the one of the page.
  define: {
    'import.meta.env.FLAB_PORT': JSON.stringify(command === 'serve' ? new URL(flab).port : null),
  },
  build: { outDir: mode === 'sample' ? 'dist-sample' : 'dist' },
  server: {
    host: 'localhost',
    port,
    // The page of a repository gives its own file out, which is an example of the documents.
    fs: { allow: [searchForWorkspaceRoot(import.meta.dirname), '../../examples/workspaces', own] },
  },
  preview: { host: 'localhost', port, strictPort: true },
}))
