import type { Theme } from './protocol.ts'

let applied: Theme | undefined
let faces: FontFace[] = []

/**
 * Makes a theme the CSS variables of this page. The shell and every tool use it. Typefaces arrive
 * as bytes, so a tool needs no network for them.
 */
export function applyTheme(theme: Theme) {
  if (theme === applied) return
  applied = theme

  const previous = faces
  faces = theme.typefaces.map(
    ({ family, weight, range, data }) =>
      new FontFace(family, data, { weight, unicodeRange: range, display: 'swap' }),
  )
  for (const face of faces) document.fonts.add(face)
  for (const face of previous) document.fonts.delete(face)

  const root = document.documentElement
  root.dataset.theme = theme.id
  root.style.colorScheme = theme.scheme
  for (const [name, value] of Object.entries(theme.variables)) root.style.setProperty(name, value)
}
