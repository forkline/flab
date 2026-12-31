import '@forkline/flab-tool/base.css'
import './style.css'
import { asTimePasses, type ConversationSummary, connect, conversations } from '@forkline/flab-tool'

const flab = await connect<{
  inputs: { product: 'flab/product' }
  selects: { conversation: 'flab/conversation' }
}>()

const rows = conversations(document.body, {
  label: 'Conversations',
  empty: 'What you talk about is listed here.',
  onSelect: ({ ref, makes }) => {
    // It is in Tools, beside what it makes.
    if (makes) return void flab.show(ref)
    rows.change({ selected: ref.id })
    flab.select('conversation', ref)
  },
})
flab.onSelected('conversation', (ref) => rows.change({ selected: ref?.id ?? null }))

let all: ConversationSummary[] = []
const draw = () => rows.show(all)

flab.watch('product', async (product, view) => {
  try {
    all = await view.list('flab/conversation')
    rows.change({ product: product?.id })
    // Those of other products only if somebody has to answer, so that nobody overlooks them.
    all = all.filter(
      (one) => !product || !one.product || one.state === 'asking' || one.product === product.id,
    )
    draw()
  } catch (error) {
    rows.fail(`The conversations can’t be read. ${(error as Error).message}`, '')
  }
})

asTimePasses(draw)
