import '@forkline/flab-tool/base.css'
import './style.css'
import {
  connect,
  dateOf,
  type NoteProblem,
  type ProductNote,
  text,
  visibly,
} from '@forkline/flab-tool'

const flab = await connect<{ inputs: { note: 'flab/note' } }>()

const page = document.createElement('article')
const words = document.createElement('div')
const body = text(words, { heading: 3, onLink: (target) => void flab.open(target) })
const status = document.createElement('p')
status.setAttribute('role', 'status')
document.body.append(status, page)

flab.watch('note', async (ref, view) => {
  if (!ref) return say('Select a note.')
  try {
    draw(await view.read(ref))
  } catch (error) {
    say(`This note can’t be read. ${(error as Error).message}`)
  }
})

function say(what: string) {
  status.textContent = what
  page.hidden = true
}

function element<K extends keyof HTMLElementTagNameMap>(tag: K, content = '', name = '') {
  const it = document.createElement(tag)
  // Somebody else may have written it, so what draws nothing is shown.
  it.textContent = visibly(content)
  if (name) it.className = name
  return it
}

function part(title: string, ...inside: Node[]) {
  const it = element('section')
  it.setAttribute('aria-label', title)
  it.append(element('h3', title), ...inside)
  return it
}

function items(lines: (string | Node)[]) {
  const it = element('ul')
  for (const line of lines) {
    const item = element('li')
    item.append(typeof line === 'string' ? visibly(line) : line)
    it.append(item)
  }
  return it
}

function problem({ line, message, fix }: NoteProblem) {
  return `${line ? `Line ${line}: ` : ''}${message} ${fix}`
}

/** Opens Flab's form. Only the person commits there. */
async function change({ ref }: ProductNote) {
  const result = await flab.request('flab/note.edit', ref)
  if (result.result === 'refused') status.textContent = result.reason
}

/** Opens Flab's form with the new name in place of the old one. */
async function useNewPath({ ref }: ProductNote, from: string, to: string) {
  const result = await flab.request('flab/note.edit', ref, { renamed_from: from, renamed_to: to })
  if (result.result === 'refused') status.textContent = result.reason
}

function button(label: string, press: () => unknown) {
  const it = element('button', label)
  it.type = 'button'
  it.addEventListener('click', () => void press())
  return it
}

async function confirm({ ref }: ProductNote) {
  const result = await flab.request('flab/note.confirm', ref)
  if (result.result === 'refused') status.textContent = result.reason
}

/** Whether what the note is about changed. It never says that the note is wrong. */
function standing(note: ProductNote) {
  const { confirmed, changed = [], unmatched = [], unsure, may_confirm } = note
  if (!note.about?.length) return []
  const inside: Node[] = []
  if (confirmed) {
    const since = dateOf(Date.parse(confirmed))
    const many = changed.length === 1 ? '1 file' : `${changed.length} files`
    const said = changed.length
      ? `${many} that this is about changed since ${since}.`
      : `No file that this is about changed since ${since}.`
    inside.push(element('p', said, changed.length ? 'attention' : 'quiet'))
    const several = note.repository.length > 1
    const lines = changed.map(({ repository, path, now }) => {
      const line = element('span')
      line.append(element('code', several ? `${repository}:${path}` : path))
      if (!now) return line
      line.append(' is now ', element('code', now))
      // Only an entry that names the file can get the new name.
      const names = note.about?.some((entry) => entry === path || entry === `${repository}:${path}`)
      if (names)
        line.append(
          ' ',
          button('Use the new path', () => useNewPath(note, path, now)),
        )
      return line
    })
    if (lines.length) inside.push(items(lines))
  } else if (unsure) {
    inside.push(
      element('p', `Flab can’t tell whether what this is about changed. ${unsure}`, 'quiet'),
    )
  }
  // A renamed one is said above.
  const moved = new Set(changed.filter(({ now }) => now).map(({ path }) => path))
  for (const entry of unmatched.filter((one) => !moved.has(one))) {
    inside.push(element('p', `No file matches “${entry}”.`, 'attention'))
  }
  if (may_confirm) inside.push(button('Still right', () => confirm(note)))
  if (!inside.length) return []
  const section = part('Still right?', ...inside)
  section.className = 'standing'
  return [section]
}

/** A web page can be opened. A commit is only a name. */
function address(from: string) {
  if (!from.startsWith('https://')) return element('code', from)
  const it = element('button', from, 'link')
  it.type = 'button'
  it.addEventListener('click', () => void flab.open(from))
  return it
}

/** The answer is said once: at the option that it is, or else on its own. */
function decision(question: string, { options = [], answer }: ProductNote) {
  const listed = options.map((option) => {
    const chosen = option === answer
    return element('span', chosen ? `${option} (chosen)` : option, chosen ? 'chosen' : '')
  })
  const said = answer
    ? options.includes(answer)
      ? []
      : [element('p', `Answer: ${answer}`, 'chosen')]
    : [element('p', 'Not answered yet.', 'quiet')]
  return part(
    'Decision',
    element('p', question),
    ...(listed.length ? [items(listed)] : []),
    ...said,
  )
}

function draw(note: ProductNote) {
  status.textContent = ''
  page.hidden = false
  const head = element('header')
  head.append(element('h2', note.title, 'panel-title'))
  const where = element('p', `${note.product} · ${note.file}`, 'small quiet')
  const edit = element('button', 'Edit')
  edit.type = 'button'
  edit.className = 'edit'
  edit.addEventListener('click', () => void change(note))
  const parts: Node[] = [head, where, edit]
  if (note.problems?.length) {
    const wrong = element('div', '', 'attention')
    wrong.append(
      element('p', 'It has mistakes, so no agent gets it.'),
      items(note.problems.map(problem)),
    )
    parts.push(wrong)
  }
  if (note.uncommitted)
    parts.push(element('p', 'Not committed. Others don’t have it like this yet.', 'attention'))
  if (note.warnings?.length) {
    parts.push(part('Good to know', items(note.warnings.map(problem))))
  }
  parts.push(...standing(note))
  if (note.question) parts.push(decision(note.question, note))
  body.show(note.text.trim())
  parts.push(part('Text', words))
  if (note.about?.length) {
    parts.push(part('About', items(note.about.map((path) => element('code', path)))))
  }
  if (note.from?.length) parts.push(part('Came from', items(note.from.map(address))))
  const history = (note.history ?? []).map(
    ({ at, by, message }) => `${dateOf(Date.parse(at))}, ${by}: ${message}`,
  )
  parts.push(
    part(
      'History',
      history.length ? items(history) : element('p', 'Not committed yet.', 'small quiet'),
    ),
  )
  page.replaceChildren(...parts)
}
