import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  type Conversation,
  type ConversationSummary,
  connect,
  conversations,
  type View,
} from '@forkline/flab-tool'

const flab = await connect<{
  inputs: { product: 'flab/product' }
  selects: { conversation: 'flab/conversation' }
}>()

const rows = conversations(document.body, {
  label: 'Conversations',
  empty: 'What you talk about is listed here.',
  onSelect: ({ ref }) => {
    rows.change({ selected: ref.id })
    flab.select('conversation', ref)
  },
})
flab.onSelected('conversation', (ref) => rows.change({ selected: ref?.id ?? null }))

let all: ConversationSummary[] = []
/** What the agents of those at work do now, by the id of the conversation. */
let doing = new Map<string, string | undefined>()
const draw = () => rows.show(all.map((one) => ({ one, doing: doing.get(one.ref.id) })))

/** More of them at work than a person follows, and none of the others is read. */
const mostRead = 12

flab.watch('product', async (product, view) => {
  try {
    all = await view.list('flab/conversation')
    rows.change({ product: product?.id })
    // Those of other products only if somebody has to answer, so that nobody overlooks them.
    all = all.filter(
      (one) => !product || !one.product || one.state === 'asking' || one.product === product.id,
    )
    draw()
    doing = await whatTheyDo(view)
    draw()
  } catch (error) {
    rows.fail(`The conversations can’t be read. ${(error as Error).message}`, '')
  }
})

async function whatTheyDo(view: View) {
  const busy = all.filter(({ state }) => state === 'working').slice(0, mostRead)
  const read = await Promise.all(
    busy.map(async ({ ref }): Promise<[string, string | undefined]> => {
      // One that can't be read says so where it is opened.
      const talk: Conversation | undefined = await view.read(ref).catch(() => undefined)
      return [ref.id, talk?.agents?.[0]?.doing]
    }),
  )
  return new Map(read)
}

asTimePasses(draw)
