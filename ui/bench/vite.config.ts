import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'
import { themes } from '../shell/server/themes.ts'
import { serveTools } from '../shell/server/tools.ts'

const folders = ['../tools', '../tests/tools'].map((folder) => `${import.meta.dirname}/${folder}`)

export default defineConfig({
  plugins: [svelte({ configFile: false }), themes(), serveTools(folders)],
})
