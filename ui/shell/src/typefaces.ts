/**
 * The typefaces that come with Flab, in Latin letters. Other scripts use the computer's own.
 * `server/themes.ts` adds their licences to the build.
 */

import geistExt from '@fontsource-variable/geist/files/geist-latin-ext-wght-normal.woff2?url'
import geist from '@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?url'
import geistRanges from '@fontsource-variable/geist/unicode.json'
import interExt from '@fontsource-variable/inter/files/inter-latin-ext-wght-normal.woff2?url'
import inter from '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?url'
import interRanges from '@fontsource-variable/inter/unicode.json'
import jetbrainsMonoExt from '@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-ext-wght-normal.woff2?url'
import jetbrainsMono from '@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2?url'
import jetbrainsMonoRanges from '@fontsource-variable/jetbrains-mono/unicode.json'
import redHatDisplayExt from '@fontsource-variable/red-hat-display/files/red-hat-display-latin-ext-wght-normal.woff2?url'
import redHatDisplay from '@fontsource-variable/red-hat-display/files/red-hat-display-latin-wght-normal.woff2?url'
import redHatDisplayRanges from '@fontsource-variable/red-hat-display/unicode.json'
import redHatTextExt from '@fontsource-variable/red-hat-text/files/red-hat-text-latin-ext-wght-normal.woff2?url'
import redHatText from '@fontsource-variable/red-hat-text/files/red-hat-text-latin-wght-normal.woff2?url'
import redHatTextRanges from '@fontsource-variable/red-hat-text/unicode.json'
import sourceSerif4Ext from '@fontsource-variable/source-serif-4/files/source-serif-4-latin-ext-wght-normal.woff2?url'
import sourceSerif4 from '@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url'
import sourceSerif4Ranges from '@fontsource-variable/source-serif-4/unicode.json'
import type { Typeface } from '@forkline/flab-tool/protocol'

interface Shipped {
  weight: string
  latin: string
  more: string
  ranges: { latin: string; 'latin-ext': string }
}

const shipped: Record<string, Shipped> = {
  Geist: { weight: '100 900', latin: geist, more: geistExt, ranges: geistRanges },
  Inter: { weight: '100 900', latin: inter, more: interExt, ranges: interRanges },
  'JetBrains Mono': {
    weight: '100 800',
    latin: jetbrainsMono,
    more: jetbrainsMonoExt,
    ranges: jetbrainsMonoRanges,
  },
  'Red Hat Display': {
    weight: '300 900',
    latin: redHatDisplay,
    more: redHatDisplayExt,
    ranges: redHatDisplayRanges,
  },
  'Red Hat Text': {
    weight: '300 700',
    latin: redHatText,
    more: redHatTextExt,
    ranges: redHatTextRanges,
  },
  'Source Serif 4': {
    weight: '200 900',
    latin: sourceSerif4,
    more: sourceSerif4Ext,
    ranges: sourceSerif4Ranges,
  },
}

/** A typeface that Flab doesn't have, or can't load, is left out. The next one in the list is used. */
export async function loadTypefaces(families: string[]): Promise<Typeface[]> {
  const files = families.flatMap((family) => {
    const { weight, latin, more, ranges } = shipped[family] ?? {}
    if (!weight || !latin || !more || !ranges) return []
    return [
      { family, weight, url: latin, range: ranges.latin },
      { family, weight, url: more, range: ranges['latin-ext'] },
    ]
  })
  const loaded = files.map(async ({ url, ...face }) => {
    // Without credentials, for the same reason as in `public/here.js`.
    const response = await fetch(url, { credentials: 'omit' })
    if (!response.ok) throw new Error(`${url} answered ${response.status}`)
    return { ...face, data: await response.arrayBuffer() }
  })
  const results = await Promise.allSettled(loaded)
  return results.flatMap((result) => (result.status === 'fulfilled' ? [result.value] : []))
}
