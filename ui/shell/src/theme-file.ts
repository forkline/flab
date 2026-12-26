/** Reads a theme file. The format is described in docs/design/README.md. */

/** A theme file as CSS variables, with the typefaces it names. */
export interface ThemeStyle {
  name: string
  scheme: 'light' | 'dark'
  families: string[]
  variables: Record<string, string>
}

/** Turns a value into CSS, or returns undefined if it isn't allowed. */
type Value = (value: unknown) => string | undefined
interface Fields {
  [name: string]: Value | Fields
}

const color: Value = (value) =>
  typeof value === 'string' && /^#([\da-f]{6}|[\da-f]{8})$/i.test(value) ? value : undefined
/** The surfaces that everything else lies on can't be transparent. */
const solid: Value = (value) => (String(value).length === 7 ? color(value) : undefined)
const number = (value: unknown, min: number, max: number) =>
  typeof value === 'number' && value >= min && value <= max
const px =
  (min: number, max: number): Value =>
  (value) =>
    number(value, min, max) ? `${value}px` : undefined

const generic = new Set(['system-ui', 'sans-serif', 'serif', 'monospace', 'ui-monospace'])
const names = (value: unknown) => String(value).split(/\s*,\s*/)
const families: Value = (value) =>
  names(value).every((name) => /^[a-z][\w -]*$/i.test(name))
    ? names(value)
        .map((name) => (generic.has(name) ? name : `"${name}"`))
        .join(', ')
    : undefined

/** Shadows as in CSS. Checked, so a theme can't load anything. */
const shadow: Value = (value) => {
  const one = /^(inset )?(-?[\d.]+(px)? ){2,4}#[\da-f]{6}([\da-f]{2})?$/i
  return value === 'none' || (value && names(value).every((part) => one.test(part)))
    ? String(value)
    : undefined
}

const pair = { fill: color, text: color }
const title = {
  size: px(8, 96),
  weight: (value) => (number(value, 100, 900) ? String(value) : undefined),
  spacing: (value) => (number(value, -0.2, 0.2) ? `${value}em` : undefined),
} satisfies Fields

const fields: Fields = {
  colors: {
    background: solid,
    dots: color,
    panel: solid,
    code: color,
    quiet: color,
    line: color,
    text: color,
    'text-quiet': color,
    accent: { fill: solid, text: color },
    selected: pair,
    good: pair,
    attention: pair,
    bad: pair,
    added: pair,
    removed: pair,
    measure: color,
    groups: { a: color, b: color, c: color, d: color, e: color, f: color },
    navigation: { fill: solid, text: color },
    'navigation-selected': pair,
    kinds: {
      product: color,
      work: color,
      run: color,
      factory: color,
      experiment: color,
      tool: color,
    },
  },
  type: {
    text: families,
    title: families,
    answer: families,
    code: families,
    size: px(8, 32),
    'size-small': px(8, 32),
    'size-code': px(8, 32),
    'page-title': title,
    'panel-title': title,
  },
  shape: {
    panel: px(0, 48),
    button: px(0, 999),
    item: px(0, 48),
    label: px(0, 999),
    border: px(0, 4),
    'title-line': px(0, 4),
    shadow,
  },
  space: { page: px(0, 96), gap: px(0, 96), panel: px(0, 96) },
}

/** Values that a theme may leave out. */
const optional: Record<string, string> = { 'colors.dots': 'transparent' }

export function readTheme(data: unknown): ThemeStyle {
  const { name, scheme, ...rest } = isObject(data) ? data : {}
  if (typeof name !== 'string' || !name) throw new Error('name: say what the theme is called')
  if (scheme !== 'light' && scheme !== 'dark') throw new Error('scheme: use light or dark')
  const variables: Record<string, string> = {}
  read(fields, rest, [], variables)

  const { type, space } = rest as { type: Record<string, string>; space: { panel: number } }
  // A selected row needs room around its words, also in a theme without padding.
  variables['--flab-space-frame'] = `${Math.max(10, space.panel)}px`
  const used = ['text', 'title', 'answer', 'code'].flatMap((purpose) => names(type[purpose]))
  return {
    name,
    scheme,
    families: [...new Set(used)].filter((family) => !generic.has(family)),
    variables,
  }
}

/** The name of a variable is the path to its value in the file, without `colors`. */
function read(known: Fields, data: unknown, path: string[], variables: Record<string, string>) {
  if (!isObject(data)) throw new Error(`${path.join('.')}: expected a group of values`)
  for (const name of Object.keys(data)) {
    if (!Object.hasOwn(known, name))
      throw new Error(`${[...path, name].join('.')}: not part of a theme`)
  }
  for (const [name, field] of Object.entries(known)) {
    const here = [...path, name]
    const where = here.join('.')
    if (typeof field !== 'function') {
      read(field, data[name], here, variables)
      continue
    }
    const value = data[name] === undefined ? optional[where] : field(data[name])
    if (value === undefined) {
      const problem =
        data[name] === undefined ? 'missing' : `can't be ${JSON.stringify(data[name])}`
      throw new Error(`${where}: ${problem}`)
    }
    variables[`--flab-${here.filter((part) => part !== 'colors').join('-')}`] = value
  }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null
