<script lang="ts">
/**
 * Everything that can be changed later, in parts with one of them open at a time. Each thing is in
 * one part only. See `docs/decisions/0102`.
 */
import type { ConnectionAgents, Ref } from '@forkline/flab-tool'
import { onDestroy, tick, untrack } from 'svelte'
import { MediaQuery } from 'svelte/reactivity'
import type { FlabApi } from '../api.ts'
import Elsewhere from '../Elsewhere.svelte'
import { elsewhere } from '../elsewhere.svelte.ts'
import Icon from '../Icon.svelte'
import type { ReadyNow } from '../setup/now.svelte.ts'
import { isLost, Page, show } from '../setup/page.svelte.ts'
import { byProduct, hasEngine, toDos } from '../setup/todos.ts'
import { yourEditor } from '../talk/your-editor.svelte.ts'
import { visibly } from '../visibly.ts'
import Agents from './Agents.svelte'
import Connections from './Connections.svelte'
import Day from './Day.svelte'
import Engines from './Engines.svelte'
import Keys from './Keys.svelte'
import Look from './Look.svelte'
import Products from './Products.svelte'
import { PARTS, type PartName, PICTURES, placeOf } from './parts.ts'
import Repository from './Repository.svelte'
import { Values } from './values.svelte.ts'
import '../form/form.css'

interface Props {
  api: FlabApi
  /** Missing where nothing of the computer can be read, such as with sample data. */
  ready: ReadyNow | undefined
  /** The part that the address names, and what in it. Another `turn` leads there again. */
  at: { path: string[]; turn: number }
  onSaid(words: string): void
  /** The connections that give agents. */
  agents: ConnectionAgents[]
  /** Opens the map of the agents of one. */
  onAgents(ref: Ref): void
  /** A conversation in which an agent sets up the checks of a product. */
  onAskChecks(product: string): void
  onEndOfDay?: (() => void) | undefined
  /** Only where the navigation has no button for the commands. */
  onCommands?: (() => void) | undefined
}

const {
  api,
  ready,
  at,
  onSaid,
  agents,
  onAgents,
  onAskChecks,
  onEndOfDay,
  onCommands,
}: Props = $props()

const page = untrack(
  () => ready && new Page(ready, () => api.lookAgain(), (key) => void show(`row-${key}`)),
)
onDestroy(() => page?.leave())
const values = untrack(() => ready && new Values(ready))

/** The parts are beside each other, or on a small window one after another. */
const small = new MediaQuery('width < 760px')
const has = (part: PartName) => {
  if (part === 'look') return true
  if (part === 'connections') return !!api.connections
  if (part === 'engines') return !!api.ready || !!api.agentBlocks
  return !!api.ready
}
const parts = $derived((Object.keys(PARTS) as PartName[]).filter(has))
const wanted = $derived(placeOf(at.path))
const place = $derived(
  wanted && has(wanted.part) ? wanted : small.current ? undefined : { part: 'look' as const, path: [] },
)

/** How many things in a part wait for the person. */
const waiting = $derived.by((): Partial<Record<PartName, number>> => {
  const now = ready?.now
  if (!now) return {}
  const todo = new Set(toDos(now).map(({ part }) => part))
  const products = byProduct(now.products).filter((rows) => rows.some((row) => row.problem || !row.folder))
  const connections = now.connections.filter(
    (one) => !one.off && (one.problem || one.lacks.length > 0 || one.waits_for_yes),
  )
  return {
    products: products.length,
    engines: hasEngine(now) ? 0 : 1,
    connections: api.connections ? connections.length : 0,
    repository: Number(todo.has('git')) + Number(todo.has('flab')),
  }
})

let heading = $state<HTMLElement>()

/** Leads to what the address names: a line that it opens, or a field. */
async function lead() {
  await tick()
  const [what] = place?.path ?? []
  if (place?.part !== 'connections' && page && what) {
    const known = ['new', 'git', 'flab'].includes(what)
      ? what
      : what.startsWith('engine-')
        ? what
        : `product-${what}`
    const field = document.getElementById(what)
    if (field) {
      field.scrollIntoView({ block: 'center' })
      return field.focus({ preventScroll: true })
    }
    const folder = known === 'new' ? place?.path.slice(1).join('/') : ''
    if (!folder) {
      page.open = known
      return show(`row-${known}`, true)
    }
    // Its product is led to, or else the form for a new one has it. The core compares it as text, and
    // it isn't read before the person presses, so nothing takes the keyboard into the field either:
    // that would already ask for the names of folders.
    const { turn } = at
    const its = await ready?.ready.productAt(folder).catch(() => null)
    if (turn !== at.turn) return
    page.open = its ? `product-${its}` : 'new'
    return show(`row-${page.open}`, !!its)
  }
  // With one product, its checks are what is asked for.
  if (at.path[0] === 'checks' && ready?.now) {
    const [only, ...others] = byProduct(ready.now.products)
    if (only && page && others.length === 0) {
      page.open = `product-${only[0].name}`
      return show(`row-${page.open}`, true)
    }
  }
  if (at.path[0] && (isLost() || document.activeElement?.closest('main'))) heading?.focus()
}

let went = -1
const isKnown = $derived(!ready || ready.now !== undefined || ready.problem !== undefined)
$effect(() => {
  const { turn } = at
  if (!isKnown) return
  untrack(() => {
    if (turn === went) return
    went = turn
    page?.wisher.forget()
    if (page) page.open = undefined
    void lead()
  })
})

$effect(() => {
  untrack(() => void ready?.read())
})
</script>

<svelte:window onfocus={() => void ready?.read()} />

<section class="settings" aria-label="Settings">
  {#if !small.current || !place}
    <div class="side">
      <header class="title">
        <h1 class="page-title">Settings</h1>
        {#if onCommands}
          <!-- On a phone, the navigation has no button for the commands. -->
          <button aria-label={elsewhere.commands} onclick={onCommands}>
            <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
            <Elsewhere />
          </button>
        {/if}
      </header>
      <nav aria-label="Parts of Settings">
        <ul>
          {#each parts as part (part)}
            <li>
              <a class="item" href="#settings/{part}" aria-current={part === place?.part ? 'page' : undefined}>
                <Icon path={PICTURES[part]} />
                {PARTS[part]}
                {#if waiting[part]}<span class="waiting">{waiting[part]}<span class="unseen"> to do</span></span>{/if}
                {#if small.current}<span class="arrow"><Icon path="M9 6l6 6-6 6" size={16} /></span>{/if}
              </a>
            </li>
          {/each}
        </ul>
      </nav>
    </div>
  {/if}
  {#if place}
    <div class="flab-pages">
      {#if small.current}
        <!-- One way back: a form of a connection has its own, to the connections. -->
        {#if place.part === 'connections' && place.path.length > 0}
          <h1 class="unseen">Settings</h1>
        {:else}
          <h1 class="back"><a href="#settings"><Icon path="M15 6l-6 6 6 6" /> Settings</a></h1>
        {/if}
      {/if}
      {#if ready?.problem}<p class="note" role="alert">{visibly(ready.problem)}</p>{/if}
      {#if place.part === 'connections'}
        <Connections {api} path={place.path} {onSaid} {agents} {onAgents} bind:heading />
      {:else}
        <h2 bind:this={heading} class="part" tabindex="-1">{PARTS[place.part]}</h2>
        {#if place.part === 'look'}
          <Look {ready} {values} yours={yourEditor(api.talks)} />
        {:else if place.part === 'engines'}
          {#if ready?.now && page && values}<Engines {api} {page} {values} />{/if}
          {#if api.agentBlocks}<Agents blocks={api.agentBlocks} />{/if}
        {:else if ready?.now && page && values}
          {#if place.part === 'products'}
            <Products {api} {page} folder={place.path[0] === 'new' ? place.path.slice(1).join('/') : ''} onAsk={onAskChecks} />
          {:else if place.part === 'day'}
            <Day {page} {values} {onEndOfDay} />
          {:else if place.part === 'keys' && ready}
            <Keys {ready} {values} />
          {:else}
            <Repository {page} />
          {/if}
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .settings {
    display: grid;
    grid-template-columns: 220px minmax(0, 720px);
    align-items: start;
    gap: 20px 40px;
    width: 100%;
  }

  .side {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }

  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
  }

  nav ul {
    display: grid;
    gap: 2px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--flab-shape-item);
    color: var(--flab-text);
    font-weight: 500;
    text-decoration: none;
  }

  .item:hover {
    background: var(--flab-quiet);
  }

  .item[aria-current] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  .waiting {
    min-width: 22px;
    margin-left: auto;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12.5px;
    font-weight: 700;
    line-height: 20px;
    text-align: center;
  }

  .arrow {
    display: grid;
    margin-left: auto;
    color: var(--flab-text-quiet);
  }

  .waiting + .arrow {
    margin-left: 0;
  }

  .part {
    /* Only as wide as its words, for the line around it when it has the keyboard. */
    justify-self: start;
    display: flex;
    align-items: center;
    min-height: 44px;
    margin: 0;
    font: 600 22px / 1.2 var(--flab-type-title);
  }

  .back {
    margin: 0 0 -12px;
    font: inherit;
  }

  .back a {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 44px;
    margin-left: -6px;
    color: var(--flab-selected-text);
    font-weight: 600;
    text-decoration: none;
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  @media (width < 1000px) {
    .settings {
      grid-template-columns: 190px minmax(0, 1fr);
      gap: 20px 24px;
    }
  }

  @media (width < 760px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
    }

    nav ul {
      gap: 0;
    }

    .item {
      min-height: 52px;
      border-bottom: 1px solid var(--flab-line);
      border-radius: 0;
    }
  }
</style>
