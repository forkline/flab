import type { Theme } from '@forkline/flab-tool/protocol'
import blueprint from '../../themes/blueprint.yaml'
import ink from '../../themes/ink.yaml'
import night from '../../themes/night.yaml'
import paper from '../../themes/paper.yaml'
import { loadTypefaces } from './typefaces.ts'

const themes = { paper, night, ink, blueprint }
export type ThemeId = keyof typeof themes

const loaded = new Map<ThemeId, Promise<Theme>>()

export function loadTheme(id: ThemeId): Promise<Theme> {
  const { scheme, variables, families } = themes[id]
  const known = loaded.get(id)
  if (known) return known
  const theme = loadTypefaces(families).then((typefaces) => ({ id, scheme, variables, typefaces }))
  loaded.set(id, theme)
  return theme
}
