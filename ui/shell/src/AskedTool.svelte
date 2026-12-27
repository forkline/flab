<script lang="ts">
import type { Product, Ref, Run } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { untrack } from 'svelte'
import type { Preview as Built, Edits, FlabApi, LocalTool } from './api.ts'
import {
  type Chosen,
  commandsOf,
  type Failure,
  isReady,
  rounds,
  wishWith,
  wordsOfFailures,
} from './asked.ts'
import Conflict from './Conflict.svelte'
import type { Editor } from './editor.svelte.ts'
import Preview from './Preview.svelte'
import { folderFor } from './panel-form.svelte.ts'
import Rights from './Rights.svelte'
import { newRights, rightsNow } from './rights.ts'
import type { Services } from './Slot.svelte'
import { type Adds, when } from './shared.ts'
import { visibly } from './visibly.ts'
import WishForm from './WishForm.svelte'
import { watched } from './watched.svelte.ts'

/** What an agent makes of a request, until the person keeps it or not. See decision 0015. */
interface Props {
  api: FlabApi
  edits: Edits
  editor: Editor
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  /** The id of the run. */
  id: string
  tools: LocalTool[]
  /** Shows everything that Flab knows about the run. */
  onOpenRun(run: Ref): void
  onKept(words: string): void
}

const {
  api,
  edits,
  editor,
  services,
  theme,
  adds,
  product,
  id,
  tools,
  onOpenRun,
  onKept,
}: Props = $props()

const ref = $derived<Ref<'flab/run'>>({ connection: 'local', kind: 'flab/run', id })
const record = untrack(() => watched(api, (reader) => reader.read(ref) as Promise<Run>))
$effect(() => () => record.close())
const run = $derived(record.value)
const asked = $derived(run?.tool)
/** Its folder, or nothing for a new one. Texts, so that not every news of the run builds a preview. */
const given = $derived(asked && (asked.new ? '' : asked.name))
const isWorking = $derived(run?.state === 'running' || run?.state === 'queued')
/** The agent's last words. */
const said = $derived(run?.visits.findLast(({ said }) => said?.length)?.said?.at(-1))
const answers = $derived(run?.answers.filter(({ message }) => message) ?? [])

// What there is to look at

let built = $state.raw<Built>()
/** Another preview stays on the screen while there are mistakes. */
let tool = $state.raw<LocalTool>()
let folder = $state('')
let problem = $state<string>()
let turn = 0
const round = $derived(run ? rounds(run) : 0)
$effect(() => {
  if (given !== undefined && round > 0) void look(untrack(() => folder) || given)
})

/** Builds what the agent has made. The approval of a command belongs to the name of the folder. */
async function look(name: string) {
  const mine = ++turn
  try {
    let wanted = name
    let next = await edits.previewOf(wanted || 'new-tool', { run: id })
    if (!wanted && next.tool) {
      wanted = freeName(folderFor(next.tool.title) || 'new-tool')
      next = await edits.previewOf(wanted, { run: id })
    }
    if (mine !== turn) return
    problem = undefined
    folder = wanted
    built = next
    if (next.tool) tool = next.tool
  } catch (error) {
    if (mine === turn) problem = String(error)
  }
}

function freeName(name: string) {
  const isFree = (name: string) => !tools.some((tool) => tool.name === `local/${name}`)
  let free = name
  for (let count = 2; !isFree(free); count++) free = `${name}-${count}`
  return free
}

function rename(name: string) {
  const clean = folderFor(name)
  if (clean) void look(clean)
}

const isTaken = $derived(
  asked?.new === true && tools.some(({ name }) => name === `local/${folder}`),
)

// What it may do, which the person sees before its code runs

const saved = $derived(asked?.new ? undefined : tools.find(({ name }) => name === `local/${asked?.name}`))
let seen = $state.raw(untrack(() => rightsNow(undefined, adds)))
const fresh = $derived(tool ? newRights(tool, [...rightsNow(saved, adds), ...seen], adds) : [])

function showIt() {
  if (tool) seen = [...seen, ...rightsNow(tool, adds)]
}

// What the person does with it

let text = $state('')
let chosen = $state.raw<Chosen>()
let pointing = $state(false)
let busy = $state(false)
let failed = $state<string>()
let conflict = $state.raw<{ base: string | null; diff: string }>()
/** What fails in the preview, which only the person sees. */
let failures = $state.raw<Failure[]>([])
/** The round that they asked the agent to repair, so that one press sends it once. */
let reported = $state<number>()

const canKeep = $derived(
  Boolean(tool && built?.tool) && !isWorking && fresh.length === 0 && !isTaken,
)
/** An older preview says nothing about what the agent wrote last. */
const isBroken = $derived(
  !isWorking && built?.mistakes.length === 0 && fresh.length === 0 && failures.length > 0,
)
const canRepair = $derived(isBroken && run !== undefined && isReady(run) && reported !== round)

/** Does one thing at a time, and says why it didn't work. */
async function doing(what: () => Promise<string | undefined>) {
  if (busy) return
  busy = true
  failed = undefined
  failed = await what().catch((error) => String(error))
  busy = false
}

async function answer(option: string, message?: string) {
  const { question } = run ?? {}
  if (!question) return 'Nobody waits for this any more.'
  const values = { question: question.id, answer: option, ...(message && { message }) }
  return whyNot(await api.act(null, 'flab/run.answer', ref, values))
}

const act = (action: 'cancel' | 'resume') =>
  doing(async () => whyNot(await api.act(null, `flab/run.${action}`, ref)))

function whyNot(result: Awaited<ReturnType<FlabApi['act']>>) {
  if (result.result === 'done') return undefined
  const reason = 'reason' in result ? result.reason : undefined
  return reason ?? 'Flab didn’t answer, so nobody knows whether it happened.'
}

const change = () =>
  doing(async () => {
    const why = await answer('change', wishWith(text, chosen))
    if (why === undefined) {
      text = ''
      chosen = undefined
    }
    return why
  })

const repair = () =>
  doing(async () => {
    const of = round
    const words = `The preview fails. Please repair the tool.\n\n${wordsOfFailures(failures)}`
    const why = await answer('change', words)
    if (why === undefined) reported = of
    return why
  })

const keep = (base: string | null = null) =>
  doing(async () => {
    if (!tool) return
    conflict = undefined
    const title = visibly(tool.title)
    const how = await editor.do({
      tool: folder,
      edit: { do: 'take', run: id, base },
      title: asked?.new ? `Add “${title}” to your tools?` : `Change “${title}”?`,
      yes: 'Keep it',
      about: 'An agent wrote these files. Flab hasn’t judged what they do.',
    })
    if (how === 'no') return
    if (typeof how === 'object') {
      conflict = how
      return
    }
    // The files are safe by now. The run only has to know that nobody waits for it.
    if (run && isReady(run)) {
      const why = await answer('finished')
      if (why) return `The tool is in tools/${folder}, but its run still waits. ${why}`
    }
    onKept(
      how === 'same'
        ? `tools/${folder} already has exactly this.`
        : `“${title}” is in tools/${folder}. You can take that back in its history.`,
    )
  })

const states = {
  queued: 'The agent is about to start.',
  running: 'The agent is working on it.',
  waiting: 'It’s your turn.',
  unknown: 'The agent stopped half way, maybe because the computer was restarted.',
  finished: '',
}
const status = $derived.by(() => {
  if (!run) return 'Loading…'
  if (run.state !== 'finished') {
    if (isWorking && round > 0 && !isReady(run)) return 'The agent is working on it again.'
    return states[run.state]
  }
  if (run.result === 'cancelled') return 'You threw this away. Flab still has it.'
  if (run.result === 'succeeded') return 'This is finished.'
  return `The agent didn’t get there. ${visibly(run.reason ?? '')}`
})
</script>

{#if record.problem !== undefined && !run}
  <p class="note" role="alert">{visibly(String(record.problem))}</p>
{:else if run && !asked}
  <p>This run isn’t about a tool.</p>
{:else}
  <div class="page">
    <div class="talk">
      <section aria-label="What you asked for">
        <p class="wish">{visibly(run?.title ?? '')}</p>
        {#each answers as { at, message } (at)}
          <p class="wish"><span class="quiet small">{when(at)}</span><br>{visibly(message ?? '')}</p>
        {/each}
      </section>
      <p role="status"><strong>{status}</strong></p>
      {#if said && !isWorking}<p class="said">{visibly(said)}</p>{/if}

      {#if failed}<p class="note" role="alert">{visibly(failed)}</p>{/if}
      {#if conflict}
        <Conflict
          changes={conflict.diff}
          what="You changed the tool since you asked"
          theirs="Leave my tool as it is"
          mine="Put the agent’s over it"
          onReload={() => (conflict = undefined)}
          onOverwrite={() => keep(conflict?.base)}
        />
      {/if}

      {#if tool && round > 0 && !isWorking}
        {#if asked?.new}
          <label class="folder">
            <span>Its folder: <code>tools/</code></span>
            <input value={folder} autocomplete="off" onchange={(event) => rename(event.currentTarget.value)}>
          </label>
          {#if isTaken}<p class="note" role="alert">You already have a tool in tools/{folder}. Choose another name.</p>{/if}
        {/if}
        <div class="buttons">
          {#if canRepair}
            <button class="yes" aria-disabled={busy} onclick={repair}>Ask the agent to fix it</button>
          {/if}
          <button
            class={{ yes: !isBroken }}
            aria-disabled={!canKeep || busy}
            onclick={() => canKeep && keep()}
          >
            Keep it…
          </button>
          {#if run?.state === 'waiting'}
            <button aria-disabled={busy} onclick={() => act('cancel')}>Throw it away</button>
          {/if}
        </div>
        {#if fresh.length > 0}<p class="quiet small">Look at what it may do first.</p>{/if}
      {/if}

      {#if run && isReady(run)}
        <WishForm
          label="What else should change?"
          yes="Ask for this"
          bind:text
          bind:chosen
          bind:pointing
          canPoint={tool !== undefined && fresh.length === 0}
          {busy}
          onSend={change}
        />
      {:else if run?.state === 'waiting' && run.question}
        <p>{visibly(run.question.text)}</p>
        {#each run.context.flatMap((entry) => entry.failed_checks) as { name, output } (name)}
          <p>The check {visibly(name)} said{output.shortened ? ' in the end' : ''}:</p>
          <pre>{visibly(output.text)}</pre>
        {/each}
        <div class="buttons">
          {#each run.question.options as option (option)}
            <button aria-disabled={busy} onclick={() => doing(() => answer(option))}>{visibly(option)}</button>
          {/each}
        </div>
      {:else if run?.state === 'unknown'}
        <div class="buttons"><button aria-disabled={busy} onclick={() => act('resume')}>Go on</button></div>
      {:else if isWorking}
        <div class="buttons"><button aria-disabled={busy} onclick={() => act('cancel')}>Stop</button></div>
      {/if}
      <p><button onclick={() => onOpenRun(ref)}>See everything the agent did</button></p>
    </div>

    <div class="look">
      {#if problem && round > 0}<p class="note" role="alert">{visibly(problem)}</p>{/if}
      {#if built && built.mistakes.length > 0}
        <div class="note" role="status">
          <p>What the agent wrote last has a mistake:</p>
          <ul>
            {#each built.mistakes as { message, fix } (message)}<li>{visibly(message)} {visibly(fix)}</li>{/each}
          </ul>
        </div>
      {/if}
      {#if tool && fresh.length > 0}
        <Rights
          title={visibly(tool.title)}
          rights={fresh}
          isMore={saved !== undefined || seen.length > 0}
          onSeen={showIt}
        />
      {:else if tool}
        <Preview
          {api}
          {tool}
          said={isWorking
            ? 'This is how it was before the agent went on.'
            : built?.mistakes.length
              ? 'This is the last preview without a mistake.'
              : 'A preview with your real data. It isn’t in your tools yet.'}
          commands={commandsOf(api.commands, tool.version ?? '')}
          {services}
          {theme}
          {adds}
          {product}
          {pointing}
          onPointed={(found) => {
            pointing = false
            if (found) chosen = found
          }}
          onFailures={(found) => (failures = found)}
        />
      {:else}
        <p class="quiet">The preview appears here when the agent has something to show.</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
    gap: var(--flab-space-gap);
  }

  @media (width >= 1000px) {
    .page {
      grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    }
  }

  .talk,
  .look {
    display: grid;
    gap: 14px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .wish {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-quiet);
    white-space: pre-wrap;
  }

  .wish + .wish {
    margin-top: 8px;
  }

  .said {
    white-space: pre-wrap;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .folder {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  input {
    flex: 1 1 160px;
    min-width: 0;
    min-height: 44px;
    padding: 0 10px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .yes {
    justify-self: start;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  .note {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .look ul {
    display: grid;
    gap: 6px;
    padding-left: 20px;
    list-style: disc;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    white-space: pre-wrap;
  }
</style>
