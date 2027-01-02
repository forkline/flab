<script lang="ts">
/**
 * Setup: the few steps until Flab works, one at a time, and then a first run. What is set up is
 * changed in Settings. Only a person on Flab's page can do any of it. See `docs/decisions/0102`.
 */
import { onDestroy, tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import Elsewhere from '../Elsewhere.svelte'
import { elsewhere } from '../elsewhere.svelte.ts'
import Row from '../form/Row.svelte'
import Icon from '../Icon.svelte'
import type { ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import AddProduct from './AddProduct.svelte'
import EngineResults from './EngineResults.svelte'
import EngineStep from './EngineStep.svelte'
import FirstRun from './FirstRun.svelte'
import FlabForm from './FlabForm.svelte'
import GitForm from './GitForm.svelte'
import LocateForm from './LocateForm.svelte'
import type { ReadyNow } from './now.svelte.ts'
import { isLost, Page, shortPath, show } from './page.svelte.ts'
import { byProduct, engineTitle, installed, mainEngine, othersTried, type Part, runnable, toDos } from './todos.ts'
import '../form/form.css'

interface Props {
  api: FlabApi
  ready: ReadyNow
  /** The part that the address names. Another `turn` leads there again. */
  part: { name: string; folder: string; turn: number }
  /** Without a product it goes on to the conversation that was asked for. */
  thenLook: boolean
  /** What Flab knows of this changed, so it looks again. */
  onChanged(): void
  onStartRun(product: string, factory: string): void
  /** Another part of Settings, in place of this address. */
  onSettings(part: string): void
  /** Only where the navigation has no button for the commands. */
  onCommands?: (() => void) | undefined
}

const { api, ready, part, thenLook, onChanged, onStartRun, onSettings, onCommands }: Props = $props()

const page = untrack(() => new Page(ready, onChanged, () => void next()))
onDestroy(page.leave)

const now = $derived(ready.now)
/** The person closed the step that opens by itself. */
const CLOSED = 'none'
const todos = $derived(now ? toDos(now, page.tries.going) : [])
/** The first that can be done now, unless the person opened another one. */
const first = $derived(todos.find((one) => !one.waits)?.part)
/** The engines that were tried beside the one that works now, which people can still look at. */
const RESULTS = 'engine-results'
const results = $derived(now ? othersTried(now, page.tries) : undefined)
const open = $derived(
  page.open === CLOSED ||
    (page.open === RESULTS && results) ||
    todos.some((one) => one.part === page.open)
    ? page.open
    : first,
)
/** How long somebody can still have aimed at a step that was closed, in milliseconds. */
const MOMENT = 700
/** When a step last opened by itself. */
let opened = Number.NEGATIVE_INFINITY
$effect(() => {
  if (open && open !== page.open) opened = performance.now()
})

function toggle(part: Part | typeof RESULTS) {
  const isMeantToOpen = page.open !== part && performance.now() - opened < MOMENT
  page.open = open === part && !isMeantToOpen ? CLOSED : part
}
/** The folder that an address gave for a new product. */
let folder = $state('')

const canRun = $derived(
  !!now && todos.length === 0 && runnable(now).length > 0 && installed(now).length > 0,
)
const wantsRun = $derived(part.name === 'first-run')

interface Step {
  part: Part
  title: string
  /** What is there, once it is. */
  value: (now: ReadyState) => string
}
const STEPS: Step[] = [
  { part: 'git', title: 'Your name in Git', value: ({ git }) => git.name ?? '' },
  { part: 'flab', title: 'Your Flab repository', value: ({ flab }) => shortPath(flab ?? '') },
  { part: 'engine', title: 'An engine', value: (now) => mainEngine(now)?.title ?? '' },
  {
    part: 'product',
    title: 'A product',
    value: ({ products }) => {
      const [only, ...others] = byProduct(products)
      return others.length > 0 ? `${others.length + 1} products` : (only?.[0].name ?? '')
    },
  },
]
const done = $derived(STEPS.length - todos.length)
const unlocated = $derived(now?.products.filter((one) => !one.folder && one.repository) ?? [])

/** After a step, the keyboard goes on to what is next. */
async function next() {
  await tick()
  // A step can have more than one thing to do, and stays open until all of them are done.
  if (!todos.some((one) => one.part === page.open && !one.waits)) page.open = undefined
  await tick()
  if (open && open !== CLOSED) await show(`row-${open}`, true)
  else await show('first-run', false)
}

/** Whether the step of the engine was done, as far as this page knew. */
let had: boolean | undefined
$effect(() => {
  const has = now && !todos.some((one) => one.part === 'engine')
  untrack(() => {
    // A try that somebody pressed finished the step, and took the button that had the keyboard along.
    if (had === false && has && page.tries.asked.size > 0)
      void tick().then(() => (isLost() ? next() : undefined))
    had = has
  })
})

/** An address named a part. What is done already is changed in Settings. */
function go(name: string) {
  if (!name) return
  if (name === 'first-run') return void next()
  const wanted = name === 'add-product' ? 'product' : name
  if (!todos.some((one) => one.part === wanted) || (part.folder && unlocated.length > 0))
    return onSettings(part.folder ? `products/new/${encodeURIComponent(part.folder)}` : name)
  page.open = wanted
  folder = part.folder
  // Nothing takes the keyboard into a field that an address filled in: that would already ask for
  // the names of folders.
  void show(`row-${wanted}`, !part.folder)
}

let went = -1
const isKnown = $derived(now !== undefined)
$effect(() => {
  const { turn } = part
  if (!isKnown) return
  untrack(() => {
    if (turn === went) return
    went = turn
    go(part.name)
  })
})

$effect(() => {
  untrack(() => void ready.read())
})
</script>

<svelte:window onfocus={() => void ready.read()} />

<section class="flab-pages" aria-labelledby="setup-title">
  <header class="title">
    <div>
      <h1 id="setup-title" class="page-title">{now && todos.length === 0 ? 'Flab is ready' : 'Setup'}</h1>
      {#if now && todos.length > 0}<p class="quiet">{done} of {STEPS.length} done</p>{/if}
    </div>
    {#if onCommands}
      <!-- On a phone, the navigation has no button for the commands. -->
      <button aria-label={elsewhere.commands} onclick={onCommands}>
        <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
        <Elsewhere />
      </button>
    {/if}
  </header>
  {#if ready.problem}<p class="note" role="alert">{visibly(ready.problem)}</p>{/if}
  {#if page.used}
    {const { name, change } = $derived(page.used)}
    <div role="status" class="buttons">
      <span>
        {change.name === 'conversation.engine' ? 'New conversations now use' : 'Tools are now made with'}
        {visibly(engineTitle(now, name))}.
        {#if change.also}The model “{visibly(String(change.also.old.value))}” is cleared.{/if}
      </span>
      <button onclick={() => void page.undoUse()}>Undo</button>
    </div>
  {/if}
  {#if now}
    {#if thenLook && todos.length > 0}
      <p role="status">Once there is a product, Flab goes on to the conversation.</p>
    {/if}
    {#if wantsRun && todos.length > 0}<p role="status">A first run comes next.</p>{/if}
    {#if canRun && (!now.steps.ran || wantsRun)}
      <section id="first-run" class="card" tabindex="-1" aria-labelledby="first-run-title">
        <h2 id="first-run-title" class="panel-title">Try it with a small task</h2>
        <FirstRun {page} {now} {onStartRun} />
      </section>
    {/if}
    <ol class="card rows" aria-label="Steps">
      {#each STEPS as step (step.part)}
        {const todo = $derived(todos.find((one) => one.part === step.part))}
        {#if !todo && step.part === 'engine' && results}
          <Row
            key={step.part}
            title={step.title}
            about={results}
            value={step.value(now)}
            mark="done"
            open={open === RESULTS}
            onToggle={() => toggle(RESULTS)}
          >
            <EngineResults {page} />
            <div class="buttons"><a class="button" href="#settings/engines">Open the engines in Settings</a></div>
          </Row>
        {:else if !todo}
          <Row key={step.part} title={step.title} value={step.value(now)} mark="done" />
        {:else if todo.waits}
          <Row key={step.part} title={todo.title} value="After {todo.waits}" mark="later" />
        {:else}
          <Row
            key={step.part}
            title={todo.title}
            about={todo.why}
            mark="next"
            open={open === step.part}
            onToggle={() => toggle(step.part)}
          >
            {#if step.part === 'git'}
              <GitForm {now} wisher={page.wisher} />
            {:else if step.part === 'flab'}
              <FlabForm ready={page.ready} {now} wisher={page.wisher} />
            {:else if step.part === 'engine'}
              <EngineStep {page} />
            {:else if unlocated.length}
              {#each unlocated as product, index (`${product.name}\n${product.repository}`)}
                <LocateForm ready={page.ready} {now} {product} wisher={page.wisher} main={index === 0} />
              {/each}
            {:else}
              <AddProduct ready={page.ready} {now} wisher={page.wisher} given={folder} />
            {/if}
          </Row>
        {/if}
      {/each}
    </ol>
    {#if todos.length === 0}
      <div class="buttons">
        {#if api.connections && now.connections.length === 0}
          <a class="button" href="#settings/connections">Connect GitHub or another service</a>
        {/if}
        <a class="button" href="#settings">Open Settings</a>
      </div>
    {/if}
  {/if}
</section>
