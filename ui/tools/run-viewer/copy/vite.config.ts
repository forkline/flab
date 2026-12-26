import { fileURLToPath } from 'node:url'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

const library = (file: string) => fileURLToPath(new URL(`./flab-tool/${file}`, import.meta.url))

export default defineConfig({
  base: './',
  plugins: [svelte({ configFile: false })],
  resolve: {
    alias: [
      { find: /^@forkline\/flab-tool$/, replacement: library('src/index.ts') },
      { find: '@forkline/flab-tool/base.css', replacement: library('base.css') },
      { find: /^@forkline\/flab-tool\/diff$/, replacement: library('src/blocks/diff.ts') },
      { find: /^@forkline\/flab-tool\/(\w+)$/, replacement: library('src/$1.ts') },
    ],
  },
})
