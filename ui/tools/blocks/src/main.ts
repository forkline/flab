import '@forkline/flab-tool/base.css'
import './style.css'
import { type Block, connect } from '@forkline/flab-tool'
import { samples } from './samples.ts'

type Example = (place: HTMLElement) => Block<unknown, unknown>
const examples = import.meta.glob<Example>('./examples/*.ts', { eager: true, import: 'default' })
const sources = import.meta.glob<string>('./examples/*.ts', {
  eager: true,
  import: 'default',
  query: '?raw',
})

const about: [name: string, words: string][] = [
  ['agents', 'Who works, who asks you and what failed, and who started whom.'],
  ['table', 'Rows with columns, sorting and a selection.'],
  ['list', 'One line and a quiet second line, with a state and up to two actions.'],
  ['board', 'Things in columns, such as work by its state, with a count for each.'],
  ['number', 'One value with a label and a comparison.'],
  ['bars', 'Values by group, or a share of a limit.'],
  ['line', 'Values over time. Missing ones leave a gap.'],
  ['timeline', 'Things with a start, an end and a state.'],
  ['status', 'A word with a colour, never only the colour.'],
  ['text', 'Markdown, without HTML, and without loading images.'],
  ['log', 'Lines as they arrive. Follows the end until you scroll up.'],
  ['diff', 'Files with added and removed lines, from git diff.'],
  ['form', 'Labelled fields, with what is wrong next to each.'],
  ['stages', 'A factory as a drawing, with the state of a run on it.'],
]

const element = (tag: string, className: string, ...content: (Node | string)[]) => {
  const made = document.createElement(tag)
  if (className) made.className = className
  made.append(...content)
  return made
}

/** The example as you would write it in a tool: without the function around it. */
function readable(source: string) {
  const [head = '', body = ''] = source.split(/export default \(place: HTMLElement\) => \{\n/)
  const lines = body.split('\n').filter((line) => !/^(}| {2}return \w+)$/.test(line))
  const code = lines.map((line) => line.replace(/^ {2}/, '')).join('\n')
  return `${head.trim()}\n\n${code.trim()}`.replace(/\bplace\b/, 'document.body')
}

/** These need the whole width to show what they can do. */
const wide = new Set([
  '10,000 rows, with a selection',
  'Six groups',
  'Several files',
  'With a selection, actions and an empty column',
  'More than a column can show',
  'With a run on it',
  'Ten stages',
  'Only the way that a run took',
])

function card(caption: string, fill: (place: HTMLElement) => void) {
  const place = element('div', 'place')
  const made = element('div', 'card', element('h3', 'small quiet', caption), place)
  made.dataset.caption = caption
  if (wide.has(caption)) made.classList.add('wide')
  return { made, start: () => fill(place) }
}

await connect()

const starts: (() => void)[] = []
const links = element('nav', '')
links.setAttribute('aria-label', 'Blocks')
const page = element(
  'main',
  '',
  element('h1', 'page-title', 'Blocks'),
  element(
    'p',
    'quiet',
    'The pieces that panels and tools are made of. Each has its shortest example, what else it can do, and its other states.',
  ),
  links,
)

for (const [name, words] of about) {
  const path = `./examples/${name}.ts`
  const example = examples[path] as Example
  const code = element('pre', '', readable(sources[path] as string))
  code.tabIndex = 0
  code.setAttribute('role', 'group')
  code.setAttribute('aria-label', `Example of ${name}`)
  const cards = [
    card('Shortest example', example),
    ...(samples[name] ?? []).map(([caption, make]) => card(caption, make)),
    card('Loading', (place) => example(place).loading()),
    card('Empty', (place) => example(place).show(undefined)),
    card('Error', (place) => {
      const block = example(place)
      block.loading()
      block.fail("Flab can't read the data.", 'Check that the cluster can be reached.', () => {})
    }),
  ]
  const title = element('h2', '', name)
  const section = element(
    'section',
    name,
    title,
    element('p', 'quiet', words),
    code,
    element('div', 'cards', ...cards.map(({ made }) => made)),
  )
  title.id = name
  section.setAttribute('aria-labelledby', name)
  starts.push(...cards.map(({ start }) => start))
  const jump = element('button', 'small', name)
  jump.onclick = () => {
    title.tabIndex = -1
    title.focus()
    title.scrollIntoView()
  }
  links.append(jump)
  page.append(section)
}
document.body.append(page)
for (const start of starts) start()
