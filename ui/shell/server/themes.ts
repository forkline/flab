import { readFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { basename } from 'node:path'
import type { Plugin } from 'vite'
import { parse } from 'yaml'
import { readTheme } from '../src/theme-file.ts'

const typefaces = [
  'geist',
  'inter',
  'jetbrains-mono',
  'red-hat-display',
  'red-hat-text',
  'source-serif-4',
]

/** Lets the shell import theme files, and puts the licences of the typefaces next to them. */
export function themes(): Plugin {
  return {
    name: 'flab-themes',
    transform(code, id) {
      if (!id.endsWith('.yaml')) return
      try {
        return { code: `export default ${JSON.stringify(readTheme(parse(code)))}`, map: null }
      } catch (error) {
        this.error(`${basename(id)}: ${(error as Error).message}`)
      }
    },
    async generateBundle() {
      const { resolve } = createRequire(import.meta.url)
      for (const name of typefaces) {
        this.emitFile({
          type: 'asset',
          fileName: `assets/licences/${name}.txt`,
          source: await readFile(resolve(`@fontsource-variable/${name}/LICENSE`)),
        })
      }
    },
  }
}
