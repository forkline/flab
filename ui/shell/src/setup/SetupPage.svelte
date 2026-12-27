<script lang="ts">
/**
 * Setup: what is left to do, what is on this computer, and what can be added. Only a person on
 * Flab's page can change any of it. See `docs/decisions/0102`.
 */
import { tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import Icon from '../Icon.svelte'
import type { Wish } from '../ready.ts'
import { visibly } from '../visibly.ts'
import AddNew from './AddNew.svelte'
import type { Actions } from './actions.ts'
import Computer from './Computer.svelte'
import { held, type ReadyNow, Wisher } from './now.svelte.ts'
import type { Page } from './page.ts'
import ToDos from './ToDos.svelte'
import { byProduct, toDos } from './todos.ts'
import './setup.css'

interface Props {
  api: FlabApi
  ready: ReadyNow
  /** The part that the address names. Another `turn` leads there again. */
  part: { name: string; folder: string; turn: number }
  actions: Actions
  /** Without a product it goes on to the conversation that was asked for. */
  thenLook: boolean
  /** What Flab knows of this changed, so it looks again. */
  onChanged(): void
  onStartRun(product: string, factory: string): void
  /** Only where the navigation has no button for the commands. */
  onCommands?: (() => void) | undefined
}

const { api, ready, part, actions, thenLook, onChanged, onStartRun, onCommands }: Props = $props()

const wisher = untrack(
  () => new Wisher(ready, onChanged, (wish, from) => void settle(from, () => rowOf(wish))),
)
let open = $state<string>()
/** The folder that an address gave for a new product. */
let folder = $state('')
let trying = $state<string>()
/** The engine that was just chosen, with what it was before. */
let used = $state.raw<{ name: string; before: string | undefined }>()

/** Where the element of a part is. */
async function show(target: string, typing: boolean) {
  await tick()
  const element = document.getElementById(`setup-${target}`)
  if (!element) return
  element.scrollIntoView({ block: 'start' })
  const field = typing ? element.querySelector<HTMLElement>('input, select, button.main') : null
  ;(field ?? element).focus({ preventScroll: true })
}

function go(name: string) {
  const now = ready.now
  if (!now) return
  const todos = toDos(now)
  if (todos.some((one) => one.part === name)) return void show(`todo-${name}`, true)
  // A first run comes after all that is still to do.
  const [first] = todos
  if (name === 'first-run' && first) return void show(`todo-${first.part}`, true)
  if (name === 'add-product') {
    if (toDos(now).some((one) => one.part === 'product')) return go('product')
    open = 'add-product'
    return void show('add-product', true)
  }
  if (name === 'checks') {
    const changeable = byProduct(now.products).filter((rows) => rows.every((row) => !row.problem))
    const [only, ...others] = changeable
    if (!only || others.length > 0) return void show('products', false)
    open = `product:${only[0].name}`
    return void show(`product-${only[0].name}`, true)
  }
  const places: Record<string, string> = {
    product: 'products',
    engine: 'engine',
    'first-run': 'first-run',
    'add-new': 'add',
    'add-connection': 'add-connection',
  }
  const target = Object.hasOwn(places, name) ? (places[name] as string) : name
  void show(target, name === 'first-run')
}

/** An address gave a folder. Its product is led to, or else the form for a new one has it. */
async function offer(given: string) {
  const { turn } = part
  const known = await ready.ready.productAt(given).catch(() => null)
  const now = ready.now
  // Another address was followed meanwhile.
  if (!now || turn !== part.turn) return
  if (known) return void show(`product-${known}`, false)
  folder = given
  // Nothing takes the keyboard into the field: that would already ask for the names of folders.
  const todo = toDos(now).some((one) => one.part === 'product')
  if (todo && !now.products.some((one) => !one.folder && one.repository))
    return void show('todo-product', false)
  open = 'add-product'
  void show('add-product', false)
}

/** The row under "On this computer" that says what a wish made. */
function rowOf(wish: Wish): string {
  const products = ready.now?.products ?? []
  if (wish.what === 'git_name') return 'git'
  if (wish.what === 'flab') return 'flab'
  if (wish.what === 'change_product') return `product-${wish.product}`
  if (wish.what === 'locate')
    return `product-${products.find((one) => one.repository === wish.repository)?.name}`
  if (wish.what === 'product')
    return `product-${products.find((one) => one.folder === wish.folder)?.name ?? wish.name}`
  return `engine-${wish.engine}`
}

/**
 * After a change, the keyboard would be nowhere if what had it is gone. From "To do" it goes on to
 * what is next there, and else to the row that says what was done.
 */
async function settle(from: string | undefined, row: () => string) {
  await tick()
  if (document.activeElement && document.activeElement !== document.body) return
  const now = ready.now
  if (!now) return
  if (from?.startsWith('setup-todo-')) {
    const [next] = toDos(now)
    const still = document.getElementById(from) ? from.slice('setup-'.length) : undefined
    const target = still ?? (next && `todo-${next.part}`)
    if (target) return show(target, true)
  }
  await show(row(), false)
}

let went = -1
const isKnown = $derived(ready.now !== undefined)
$effect(() => {
  const { name, folder: given, turn } = part
  if (!isKnown) return
  untrack(() => {
    if (turn === went) return
    went = turn
    if (name === 'add-product' && given) void offer(given)
    else if (name) go(name)
  })
})

$effect(() => {
  untrack(() => void ready.read())
})

async function check(engine: string) {
  if (trying) return
  wisher.forget()
  const from = held()
  trying = engine
  try {
    await ready.ready.tryEngine(engine)
  } catch (error) {
    wisher.fail(`engine:${engine}`, error)
  }
  trying = undefined
  await ready.read()
  await settle(from, () => `engine-${engine}`)
}

async function useEngine(engine: string) {
  wisher.forget()
  used = undefined
  const from = held()
  try {
    const { old } = await ready.ready.set({ name: 'conversation.engine', value: engine })
    used = { name: engine, before: old.set ? String(old.value) : undefined }
  } catch (error) {
    wisher.fail(`engine:${engine}`, error)
  }
  await ready.read()
  onChanged()
  await settle(from, () => `engine-${engine}`)
}

/** The engine that makes tools, in place of one that isn't there. */
async function useMaker(engine: string) {
  wisher.forget()
  const from = held()
  try {
    await ready.ready.set({ name: 'tool_maker.engine', value: engine })
  } catch (error) {
    wisher.fail(`engine:${engine}`, error)
  }
  await ready.read()
  await settle(from, () => `engine-${engine}`)
}

async function undoUse() {
  const last = used
  if (!last) return
  used = undefined
  // Only if it is still the one that was chosen here.
  const was = { set: true, value: last.name }
  try {
    await ready.ready.set(
      last.before === undefined
        ? { name: 'conversation.engine', usual: true, was }
        : { name: 'conversation.engine', value: last.before, was },
    )
  } catch (error) {
    wisher.fail(`engine:${last.name}`, error)
  }
  await ready.read()
  onChanged()
}

const page: Page = {
  get now() {
    // Only shown once it is known.
    return ready.now as NonNullable<ReadyNow['now']>
  },
  get ready() {
    return ready.ready
  },
  wisher,
  get open() {
    return open
  },
  get folder() {
    return folder
  },
  get trying() {
    return trying
  },
  get used() {
    return used
  },
  toggle(key) {
    wisher.forget()
    open = open === key ? undefined : key
  },
  close() {
    open = undefined
  },
  go,
  check,
  useEngine,
  useMaker,
  undoUse,
  async lookAgain() {
    await ready.read()
    onChanged()
  },
}
</script>

<svelte:window onfocus={() => void ready.read()} />

<section class="setup flab-setup" aria-labelledby="setup-title">
  <header>
    <div class="title">
      <h1 id="setup-title" class="page-title">Setup</h1>
      {#if onCommands}
        <!-- On a phone, the navigation has no button for the commands. -->
        <button aria-label="Commands" onclick={onCommands}>
          <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
        </button>
      {/if}
    </div>
    <p class="quiet">What Flab found on this computer, what is left to do, and what you can add.</p>
  </header>
  {#if ready.problem}<p class="note" role="alert">{visibly(ready.problem)}</p>{/if}
  {#if ready.now}
    <div class="parts">
      <div class="column">
        <ToDos {page} wantsRun={part.name === 'first-run'} {thenLook} {onStartRun} />
        <Computer {api} {page} />
      </div>
      <div class="column">
        <AddNew {api} {page} {actions} />
      </div>
    </div>
  {/if}
</section>
