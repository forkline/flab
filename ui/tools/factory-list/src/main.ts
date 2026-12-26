import '@forkline/flab-tool/base.css'
import './style.css'
import {
  connect,
  type FactorySummary,
  list,
  type Ref,
  type Tone,
  type View,
} from '@forkline/flab-tool'

type Row = FactorySummary & { id: string; now: string; note: string }

const flab = await connect<{ selects: { factory: 'flab/factory' } }>()
const factories = list<Row>(document.body, {
  label: 'Factories',
  title: 'name',
  state: 'now',
  empty:
    'No factories yet. A factory says how work gets done, in stages. Make factories/<name>/factory.yaml in your Flab repository.',
  onSelect: ({ ref }) => select(ref),
})
let selected: string | undefined

flab.onSelected('factory', (ref) => {
  selected = ref?.id
  factories.change({ selected: selected ?? null })
})

flab.watch((_, view) => void load(view))

async function load(view: View) {
  try {
    const found = await view.list('flab/factory')
    const tones: Record<string, Tone> = {}
    const rows = found.map((factory) => {
      const [now, tone] = stateOf(factory)
      if (now) tones[now] = tone
      return { ...factory, id: factory.ref.id, now, note: noteOf(factory) }
    })
    const first = selected === undefined
    selected ??= await flab.store.get<string>('selected')
    if (first) select((rows.find(({ id }) => id === selected) ?? rows[0])?.ref ?? null)
    factories.change({ tones, selected: selected ?? null })
    factories.show(rows)
  } catch (error) {
    const what = `The factories can’t be read. ${(error as Error).message}`
    factories.fail(what, '', () => load(view))
  }
}

/** The word on the right of a row, and what it means. */
function stateOf({ problems, draft, changed }: FactorySummary): [string, Tone] {
  if (problems) return [problems === 1 ? '1 mistake' : `${problems} mistakes`, 'bad']
  if (draft) return ['Draft', 'attention']
  return changed ? ['Not committed', 'quiet'] : ['', 'quiet']
}

function noteOf({ stages, commit, draft, problems }: FactorySummary) {
  const words = [stages === 1 ? '1 stage' : `${stages} stages`]
  if (!commit) words.push('in no commit, so no run can use it')
  if (draft && problems) words.push('with a draft')
  return words.join(', ')
}

function select(ref: Ref<'flab/factory'> | null) {
  selected = ref?.id
  flab.select('factory', ref)
  // Only for the next visit, so it doesn't matter if Flab can't keep it.
  if (ref) flab.store.set('selected', ref.id).catch(() => {})
}
