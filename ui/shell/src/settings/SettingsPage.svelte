<script lang="ts">
/** Every setting that a person may want to change: what it does, and what is usual. */
import { tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import Icon from '../Icon.svelte'
import type { ReadyNow } from '../setup/now.svelte.ts'
import { visibly } from '../visibly.ts'
import Agents from './Agents.svelte'
import Look from './Look.svelte'
import Values from './Values.svelte'
import '../setup/setup.css'
import './settings.css'

interface Props {
  api: FlabApi
  /** Missing where nothing of the computer can be read, such as with sample data. */
  ready: ReadyNow | undefined
  /** The part that the address names. Another `turn` leads there again. */
  part: { name: string; turn: number }
  /** Only where the navigation has no button for the commands. */
  onCommands?: (() => void) | undefined
}

const { api, ready, part, onCommands }: Props = $props()

$effect(() => {
  untrack(() => void ready?.read())
})

let went = -1
const isKnown = $derived(!ready || ready.now !== undefined)
$effect(() => {
  const { name, turn } = part
  if (!isKnown) return
  untrack(() => {
    if (turn === went) return
    went = turn
    if (name) void show(name)
  })
})

async function show(name: string) {
  await tick()
  const element = document.getElementById(`settings-${name}`)
  if (!element) return
  element.scrollIntoView({ block: 'start' })
  element.querySelector<HTMLElement>('input, select')?.focus({ preventScroll: true })
}
</script>

<svelte:window onfocus={() => void ready?.read()} />

<section class="flab-setup settings" aria-labelledby="settings-title">
  <header>
    <div class="title">
      <h1 id="settings-title" class="page-title">Settings</h1>
      {#if onCommands}
        <!-- On a phone, the navigation has no button for the commands. -->
        <button aria-label="Commands" onclick={onCommands}>
          <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
        </button>
      {/if}
    </div>
    <p class="quiet">How Flab behaves. Each change is saved at once, and can be undone.</p>
  </header>
  {#if ready?.problem}<p class="note" role="alert">{visibly(ready.problem)}</p>{/if}
  <div class="parts">
    <div class="column">
      <Look />
      {#if api.agentBlocks}<Agents blocks={api.agentBlocks} />{/if}
    </div>
    <div class="column">
      {#if ready?.now}<Values {ready} now={ready.now} />{/if}
      {#if ready?.now}
        <section class="card" aria-labelledby="more-title">
          <h2 id="more-title" class="panel-title">Elsewhere</h2>
          <p class="flab-beside">
            <span>Engines, products and your Flab repository.</span>
            <a class="button" href="#setup">Open Setup</a>
          </p>
          <p class="flab-beside">
            <span>GitHub, Forgejo, Forkline and other connections.</span>
            <a class="button" href="#tools/connect">Open Connections</a>
          </p>
          <p class="small quiet">
            The values of conversations, tools and your day are kept in
            <code>{visibly(ready.now.settings.file)}</code>.
          </p>
        </section>
      {/if}
    </div>
  </div>
</section>
