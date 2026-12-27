<script lang="ts">
/**
 * Setup: what is left to do, what is on this computer, and what can be added. Only a person on
 * Flab's page can change any of it. See `docs/decisions/0102`.
 */
import { tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import AddNew from './AddNew.svelte'
import type { Actions } from './actions.ts'
import Computer from './Computer.svelte'
import { type ReadyNow, Wisher } from './now.svelte.ts'
import type { Page } from './page.ts'
import ToDos from './ToDos.svelte'
import { toDos } from './todos.ts'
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

const wisher = untrack(() => new Wisher(ready, onChanged))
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
    const changeable = now.products.filter((one) => !one.problem)
    const [only, ...others] = changeable
    if (!only || others.length > 0) return void show('products', false)
    open = `product:${only.name}`
    return void show(`product-${only.name}`, true)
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

const bare = (path: string) => path.replace(/(?<=.)\/+$/, '')

/** An address gave a folder. Its product is led to, or else the form for a new one has it. */
function offer(given: string) {
  const now = ready.now
  if (!now) return
  const known = now.products.find((one) => one.folder && bare(one.folder) === bare(given))
  if (known) return void show(`product-${known.name}`, false)
  folder = given
  // Nothing takes the keyboard into the field: that would already ask for the names of folders.
  const todo = toDos(now).some((one) => one.part === 'product')
  if (todo && !now.products.some((one) => !one.folder && one.repository))
    return void show('todo-product', false)
  open = 'add-product'
  void show('add-product', false)
}

let went = -1
const isKnown = $derived(ready.now !== undefined)
$effect(() => {
  const { name, folder: given, turn } = part
  if (!isKnown) return
  untrack(() => {
    if (turn === went) return
    went = turn
    if (name === 'add-product' && given) offer(given)
    else if (name) go(name)
  })
})

$effect(() => {
  untrack(() => void ready.read())
})

async function check(engine: string) {
  if (trying) return
  wisher.forget()
  trying = engine
  try {
    await ready.ready.tryEngine(engine)
  } catch (error) {
    wisher.fail(`engine:${engine}`, error)
  }
  trying = undefined
  await ready.read()
}

async function useEngine(engine: string) {
  wisher.forget()
  used = undefined
  try {
    const { old } = await ready.ready.set({ name: 'conversation.engine', value: engine })
    used = { name: engine, before: old.set ? String(old.value) : undefined }
  } catch (error) {
    wisher.fail(`engine:${engine}`, error)
  }
  await ready.read()
}

async function undoUse() {
  const last = used
  if (!last) return
  used = undefined
  try {
    await ready.ready.set(
      last.before === undefined
        ? { name: 'conversation.engine', usual: true }
        : { name: 'conversation.engine', value: last.before },
    )
  } catch (error) {
    wisher.fail(`engine:${last.name}`, error)
  }
  await ready.read()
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
