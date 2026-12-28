<script lang="ts">
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import type { ReadyEngine } from '../ready.ts'
import type { EngineCheck } from '../talk/source.ts'
import { checkOf } from '../talk/words.ts'
import { visibly } from '../visibly.ts'
import type { Page } from './page.ts'
import Thing, { type Tone } from './Thing.svelte'
import { engineTitle } from './todos.ts'

interface Props {
  api: FlabApi
  page: Page
  /** Another number asks the engines again. */
  turn: number
}

const { api, page, turn }: Props = $props()

const engines = $derived(page.now.engines)
/** The version and the sign-in, which only Claude Code says. */
const about = $state<Record<string, EngineCheck>>({})
const installed = $derived(engines.filter((one) => !one.missing).map(({ name }) => name).join(' '))

$effect(() => {
  void turn
  const names = installed.split(' ').filter(Boolean)
  untrack(() => {
    for (const name of names) {
      api.talks.engine(name).then(
        (check) => {
          if (check) about[name] = check
        },
        () => {},
      )
    }
  })
})

const at = (time: string) =>
  new Intl.DateTimeFormat('en-GB', {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  }).format(Date.parse(time))

function stateOf(engine: ReadyEngine): [string, Tone] {
  if (engine.missing) return ['Not installed', 'attention']
  if (about[engine.name]?.signed_in === false) return ['Not signed in', 'attention']
  if (!engine.tried) return ['Not checked', 'quiet']
  return engine.tried.ok ? ['Ready', 'good'] : ['Didn’t answer', 'bad']
}

function use(name: string) {
  void page.useEngine(name)
}
</script>

<h3 id="setup-engine" tabindex="-1">Engines</h3>
<p class="small quiet">The programs that talk to a model and change your code.</p>
<ul class="rows things">
  {#each engines as engine (engine.name)}
    {const state = $derived(stateOf(engine))}
    {const title = $derived(engineTitle(engine.name))}
    <Thing
      key="engine-{engine.name}"
      name={title}
      state={state[0]}
      tone={state[1]}
      also={engine.default && !engine.missing ? 'Used for new conversations' : undefined}
    >
      {#if engine.missing}
        <p class="small quiet">{visibly(engine.install ?? `Flab can’t find ${engine.missing}.`)}</p>
      {:else}
        <p class="small quiet">
          Found {#if engine.path}at <code>{visibly(engine.path)}</code>{:else}on this computer{/if}{engine.in_file
            ? ', with a command from settings.json'
            : ''}
        </p>
        {#if about[engine.name]}<p class="small quiet">{checkOf(about[engine.name] as EngineCheck)}</p>{/if}
        {#if engine.tried}
          <p class="small quiet">
            Checked {at(engine.tried.at)}:
            {#if engine.tried.ok}
              it answered{engine.tried.model ? `, with the model ${visibly(engine.tried.model)}` : ''}.
              It opened a session, and {engine.tried.deleted
                ? 'deleted it again'
                : 'keeps it, empty: it doesn’t delete sessions'}. Nothing was asked of a model, so a
              sign-in that has run out shows first in a conversation.
            {:else}
              it didn’t answer.
            {/if}
          </p>
          {#if engine.tried.said}<p class="note" role="status">{visibly(engine.tried.said)}</p>{/if}
          {#if !engine.tried.ok && engine.tried.details}
            <details class="small">
              <summary>What Flab and {visibly(title)} said</summary>
              <pre>{visibly(engine.tried.details)}</pre>
            </details>
          {/if}
        {/if}
        <details class="small">
          <summary>What it may do</summary>
          <p>{engine.may}</p>
          {#if engine.name === 'opencode'}
            <p>
              <a href="https://opencode.ai/docs/permissions" target="_blank" rel="noopener noreferrer">
                How to set what OpenCode asks you first
              </a>
            </p>
          {/if}
        </details>
      {/if}
      {#snippet actions()}
        {#if !engine.missing}
          <button
            aria-label="Check that {title} answers"
            aria-disabled={!!page.trying}
            onclick={() => void page.check(engine.name)}
          >
            {page.trying === engine.name ? 'Starting it…' : engine.tried ? 'Check again' : 'Check'}
          </button>
          {#if !engine.default}
            <button aria-label="Use {title} for new conversations" onclick={() => use(engine.name)}>
              Use for new conversations
            </button>
          {/if}
        {/if}
      {/snippet}
      {#snippet below()}
        {#if page.wisher.refused?.at === `engine:${engine.name}`}
          <p class="note" role="alert">{visibly(page.wisher.refused.words)}</p>
        {/if}
        {#if page.used?.name === engine.name}
          {const { change } = $derived(page.used)}
          <p role="status" class="saved">
            {change.name === 'conversation.engine' ? 'New conversations now use' : 'Tools are now made with'}
            {visibly(title)}.
            {#if change.also}
              The model “{visibly(String(change.also.old.value))}” is cleared: it was written for
              {visibly(engineTitle(String(change.old.value)))}.
            {/if}
            <button onclick={() => void page.undoUse()}>Undo</button>
          </p>
        {/if}
      {/snippet}
    </Thing>
  {/each}
</ul>
