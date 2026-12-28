<script lang="ts">
import type { Product } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { untrack } from 'svelte'
import type { Edits, FlabApi, LocalTool, Maker } from './api.ts'
import { type Chosen, wishWith } from './asked.ts'
import Preview from './Preview.svelte'
import type { Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import { Steady } from './talk/steady.svelte.ts'
import { keepUnsent, unsent } from './unsent.ts'
import { visibly } from './visibly.ts'
import WishForm from './WishForm.svelte'

/** Says what a new tool should be, or what should change in one that is there. */
interface Props {
  api: FlabApi
  edits: Edits
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  /** The folder of the tool that should change. Empty for a new one. */
  name: string
  tool: LocalTool | undefined
  live: boolean
  onAsked(run: string): void
}

const { api, edits, services, theme, adds, product, name, tool, live, onAsked }: Props = $props()

const place = untrack(() => `ask ${name}`)
let text = $state(unsent(place, ''))
let chosen = $state.raw<Chosen>()
let pointing = $state(false)
let busy = $state(false)
let problem = $state<string>()
let maker = $state.raw<Maker>()
/** Nothing until Flab has said which there are. */
let engines = $state.raw<string[]>()
let claude = $state.raw<string[]>([])
/** Empty for the one of the settings. */
let picked = $state('')
const engine = $derived(picked || maker?.engine || '')
/** The usual model of each engine, where the page can know it. */
let usual = $state.raw<Record<string, string | null>>({})
const model = $derived(engine === maker?.engine ? maker.model : usual[engine])
/** The same one while the wish is the same, so that asking again can't start a second run. */
let last = { wish: '', key: '' }

$effect(() => keepUnsent(place, text, ''))
// Which engine and model it starts, and what that engine does. Nothing is asked for with a choice
// that the person couldn't see.

/** Why they can't be shown. */
let unshown = $state<string>()
const isShown = $derived(maker !== undefined && engines !== undefined)

async function learn() {
  try {
    const [found, known] = await Promise.all([edits.maker(), api.talks.engines()])
    claude = known.engines.filter((name) => known.about?.[name]?.kind === 'claude')
    engines = known.engines
    maker = found
    unshown = undefined
    // Only for the words about it. The core knows it anyway.
    const models = await api.ready?.models().catch(() => undefined)
    usual = Object.fromEntries(Object.entries(models ?? {}).map(([name, one]) => [name, one.usual]))
  } catch (error) {
    unshown = String(error)
  }
}
// When Flab is back, it is asked again.
$effect(() => {
  if (live) untrack(() => void (isShown || learn()))
})

// The button becomes available by itself, so a press that was meant for something else can be on its way.
const asks = new Steady(
  () => '',
  () => false,
)
$effect(() => {
  void [isShown, engine]
  asks.touch()
})

async function send() {
  const wish = wishWith(text, chosen)
  // Another engine is another thing to ask for.
  const asked = JSON.stringify([wish, picked])
  if (asked !== last.wish) last = { wish: asked, key: crypto.randomUUID() }
  busy = true
  problem = undefined
  const answer = await edits.ask({
    text: wish,
    key: last.key,
    ...(name && { tool: name }),
    ...(picked && { engine: picked }),
  })
  busy = false
  if (answer.result === 'done') {
    localStorage.removeItem(place)
    return onAsked(answer.run.id)
  }
  const why = 'reason' in answer ? answer.reason : undefined
  problem = why ?? 'Flab didn’t answer, so it may have started. Asking again doesn’t start a second one.'
}
</script>

<div class={['page', tool && 'two']}>
  <div class="ask">
    <WishForm
      label={name ? 'What should change?' : 'What are you missing?'}
      hint={name
        ? 'Your tool stays as it is until you keep the result.'
        : 'Such as “what each factory cost last week”. Say what you want to see, and what you want to do with it.'}
      yes="Ask an agent"
      bind:text
      bind:chosen
      bind:pointing
      canPoint={Boolean(tool?.version)}
      {busy}
      unseen={!isShown}
      steady={asks}
      onSend={send}
    >
      {#snippet before()}
        {#if engines && engines.length > 1 && maker}
          <label class="engine">
            Engine
            <select value={engine} onchange={(event) => (picked = event.currentTarget.value)}>
              {#each engines as name (name)}
                <option value={name}>{visibly(name)}</option>
              {/each}
            </select>
          </label>
        {/if}
      {/snippet}
    </WishForm>
    {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
    {#if !isShown && unshown}
      <p class="note" role="alert">
        Flab can’t load the choices for this request, so it sends nothing. What you write stays here.
        {visibly(unshown)}
      </p>
    {:else if !isShown}
      <p class="quiet small" role="status">
        Flab is loading the choices for this request. You can send it then.
      </p>
    {/if}
    {#if maker && engines}
      <p class="quiet small">
        This starts {visibly(engine)} with {model ? `the model ${visibly(model)}` : 'the model that it uses anyway'}.
        It works in a copy, and gets your request, the tool, and what your other tools say about themselves.
        {#if api.ready}
          <a href="#settings/tool-maker">Change the usual one in Settings</a>
        {:else}
          To use another one, write <code>{'"tool_maker": { "engine": "…", "model": "…" }'}</code> into
          settings.json in Flab’s data folder.
        {/if}
      </p>
      {#if claude.includes(engine)}
        <p class="quiet small">
          Claude Code changes files here without asking. Its costs are list prices, also with a
          subscription, and the hooks and MCP servers of your Flab repository run.
        </p>
      {/if}
    {/if}
  </div>
  {#if tool?.version}
    <Preview
      {api}
      {tool}
      said="Your tool as it is now."
      label="The tool now"
      commands={api.commands}
      {services}
      {theme}
      {adds}
      {product}
      {pointing}
      onPointed={(found) => {
        pointing = false
        if (found) chosen = found
      }}
    />
  {/if}
</div>

<style>
  .engine {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  a {
    display: inline-block;
    min-height: 44px;
    align-content: center;
    color: var(--flab-selected-text);
  }

  select {
    min-height: 44px;
    padding: 0 10px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
    gap: var(--flab-space-gap);
    max-width: 720px;
  }

  .page.two {
    max-width: none;
  }

  @media (width >= 1000px) {
    .page.two {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
  }

  .ask {
    display: grid;
    gap: 14px;
    min-width: 0;
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
  }
</style>
