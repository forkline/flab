import { readdirSync, readFileSync } from 'node:fs'
import { expect } from '@playwright/test'
import { parse } from 'yaml'
import { readTheme } from '../shell/src/theme-file.ts'
import { type Color, contrast, difference, over, parseHex, sights } from './contrast.ts'
import { test } from './pressing.ts'

const folder = `${import.meta.dirname}/../themes`
const read = (file: string) => parse(readFileSync(`${folder}/${file}`, 'utf8'))
const files = readdirSync(folder)

function readColors(variables: Record<string, string>) {
  const color = (name: string) => parseHex(variables[`--flab-${name}`] as string)
  const behind = color('background')
  const surfaces: Record<string, Color> = { background: behind }
  for (const name of ['panel', 'code', 'quiet', 'selected-fill']) {
    surfaces[name] = over(color(name), behind)
  }
  return { color, surfaces }
}

/** Every pair of text and background that the format allows. See docs/design/README.md. */
function allowedPairs(variables: Record<string, string>) {
  const { color, surfaces } = readColors(variables)
  const states = ['good', 'attention', 'bad', 'added', 'removed']
  const kinds = Object.keys(variables).flatMap((name) => /^--flab-(kinds-.+)/.exec(name)?.[1] ?? [])
  expect(kinds).toHaveLength(6)

  const pairs: { name: string; text: Color; background: Color }[] = []
  // Any text on any surface.
  const texts = ['text', 'text-quiet', 'selected-text', ...states.map((s) => `${s}-text`), ...kinds]
  for (const text of texts) {
    for (const [name, background] of Object.entries(surfaces)) {
      pairs.push({ name: `${text} on ${name}`, text: color(text), background })
    }
  }
  // A state on its own fill, wherever that lies, and plain text on it too.
  for (const state of states) {
    for (const [name, surface] of Object.entries(surfaces)) {
      const background = over(color(`${state}-fill`), surface)
      for (const text of [`${state}-text`, 'text', 'text-quiet']) {
        pairs.push({ name: `${text} on ${state}-fill on ${name}`, text: color(text), background })
      }
    }
  }
  for (const group of ['accent', 'navigation', 'navigation-selected']) {
    const background = over(color(`${group}-fill`), color('navigation-fill'))
    pairs.push({ name: group, text: color(`${group}-text`), background })
  }
  return pairs
}

test('there are four themes', () => {
  expect(files.toSorted()).toEqual(['blueprint.yaml', 'ink.yaml', 'night.yaml', 'paper.yaml'])
})

for (const file of files) {
  test(`${file}: every text can be read on every background`, () => {
    const pairs = allowedPairs(readTheme(read(file)).variables).map(
      ({ name, text, background }) => ({ name, ratio: contrast(text, background) }),
    )
    const lowest = pairs.toSorted((a, b) => a.ratio - b.ratio)[0]
    test.info().annotations.push({
      type: 'contrast',
      description: `${pairs.length} pairs, lowest ${lowest?.ratio.toFixed(2)} (${lowest?.name})`,
    })
    expect(pairs.length).toBeGreaterThan(140)
    expect(pairs.filter(({ ratio }) => ratio < 4.5)).toEqual([])
  })

  test(`${file}: bars and lines can be seen, and groups can be told apart`, () => {
    const { color, surfaces } = readColors(readTheme(read(file)).variables)
    const groups = ['a', 'b', 'c', 'd', 'e', 'f'].map((letter) => `groups-${letter}`)
    const note = (type: string, values: { name: string; value: number }[]) => {
      const lowest = values.toSorted((a, b) => a.value - b.value)[0]
      const description = `lowest ${lowest?.value.toFixed(2)} (${lowest?.name})`
      test.info().annotations.push({ type, description })
      return values
    }
    // A mark needs 3 to 1. The fill of a bar that is over its limit is the text of a state.
    const seen = ['measure', 'attention-text', 'text-quiet', ...groups].flatMap((mark) =>
      Object.entries(surfaces).map(([name, surface]) => ({
        name: `${mark} on ${name}`,
        value: contrast(color(mark), surface),
      })),
    )
    expect(note('contrast', seen).filter(({ value }) => value < 3)).toEqual([])

    for (const sight of sights) {
      const pairs = groups.flatMap((one, at) =>
        groups.slice(at + 1).map((other) => ({
          name: `${one} and ${other}`,
          value: difference(color(one), color(other), sight),
        })),
      )
      const least = sight === 'normal' ? 15 : 8
      expect(note(`groups, ${sight}`, pairs).filter(({ value }) => value < least)).toEqual([])
    }
    const states = ['good', 'attention', 'bad', 'selected'].map((state) => `${state}-text`)
    const mixed = groups.flatMap((group) =>
      states.map((state) => ({
        name: `${group} and ${state}`,
        value: difference(color(group), color(state)),
      })),
    )
    expect(note('groups and states', mixed).filter(({ value }) => value < 10)).toEqual([])
  })
}

test('the difference between known colours is right', () => {
  const [black, white, red, green] = ['#000000', '#ffffff', '#c00000', '#5f6b00'].map(parseHex)
  expect(difference(black as Color, white as Color)).toBeCloseTo(100, 0)
  // This red and this green are far apart, but not without good colour vision.
  expect(difference(red as Color, green as Color)).toBeGreaterThan(20)
  expect(difference(red as Color, green as Color, 'no red')).toBeLessThan(15)
})

test('the contrast of known colours is right', () => {
  expect(contrast(parseHex('#000000'), parseHex('#ffffff'))).toBeCloseTo(21, 5)
  expect(contrast(parseHex('#777777'), parseHex('#ffffff'))).toBeCloseTo(4.48, 2)
  expect(contrast(parseHex('#00000080'), parseHex('#ffffff'))).toBeCloseTo(4, 1)
})

test('a value is named after its place in the file', () => {
  const { name, scheme, families, variables } = readTheme(read('paper.yaml'))
  expect({ name, scheme }).toEqual({ name: 'Paper', scheme: 'light' })
  expect(families).toEqual(['Inter', 'Source Serif 4', 'Georgia', 'JetBrains Mono'])
  expect(variables).toMatchObject({
    '--flab-text': '#111827',
    '--flab-good-fill': '#e9f8ef',
    '--flab-kinds-work': '#b8400b',
    '--flab-type-answer': '"Source Serif 4", "Georgia", serif',
    '--flab-type-page-title-spacing': '-0.025em',
    '--flab-shape-panel': '18px',
    '--flab-dots': 'transparent',
  })
})

test('the format in the documentation is the one that Flab reads', () => {
  const page = readFileSync(`${import.meta.dirname}/../../docs/design/README.md`, 'utf8')
  const example = parse(/```yaml\n([^`]+)```/.exec(page)?.[1] ?? '')
  const { dots, ...colors } = example.colors
  expect(dots).toMatch(/^#/)
  expect({ ...example, colors }).toEqual(read('paper.yaml'))
  expect(readTheme(example).variables['--flab-dots']).toBe(dots)
})

test('every theme has the same variables', () => {
  const [first, ...others] = files.map((file) => Object.keys(readTheme(read(file)).variables))
  for (const names of others) expect(names).toEqual(first)
})

test('mistakes in a theme are explained, and nothing can load a file', () => {
  const change = (edit: (theme: ReturnType<typeof read>) => void) => {
    const theme = read('paper.yaml')
    edit(theme)
    return () => readTheme(theme)
  }
  const wrong: [(theme: ReturnType<typeof read>) => void, string][] = [
    [(t) => delete t.colors.kinds.run, 'colors.kinds.run: missing'],
    [(t) => delete t.space, 'space: expected a group of values'],
    [(t) => (t.colors.buton = '#ffffff'), 'colors.buton: not part of a theme'],
    [(t) => (t.colors.text = 'red'), 'colors.text: can\'t be "red"'],
    [(t) => (t.colors.text = 'url(http://x.test)'), "colors.text: can't be"],
    [(t) => (t.colors.panel = '#ffffff80'), "colors.panel: can't be"],
    [(t) => (t.type.text = 'Inter; } body {'), "type.text: can't be"],
    [(t) => (t.shape.shadow = 'none, url(x)'), "shape.shadow: can't be"],
    [(t) => (t.shape.panel = '18'), "shape.panel: can't be"],
    [(t) => (t.scheme = 'auto'), 'scheme: use light or dark'],
  ]
  for (const [edit, message] of wrong) expect(change(edit)).toThrow(message)
  expect(() => readTheme(null)).toThrow('name: say what the theme is called')
})
