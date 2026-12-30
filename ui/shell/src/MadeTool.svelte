<script lang="ts">
import type { Conversation, Product, Ref } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { untrack } from 'svelte'
import type { Preview as Built, Edits, FlabApi, LocalTool, MadePanel } from './api.ts'
import { type Chosen, type Failure, wishWith, wordsOfFailures } from './asked.ts'
import Conflict from './Conflict.svelte'
import type { Editor } from './editor.svelte.ts'
import { takeKeep, toolIn } from './made-in-talk.ts'
import { takesBack } from './made-yes.svelte.ts'
import OpenPreview from './OpenPreview.svelte'
import Rights from './Rights.svelte'
import { inWords, newRights, rightsNow } from './rights.ts'
import type { Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import { works } from './talk/words.ts'
import { quoted, visibly } from './visibly.ts'
import WishForm from './WishForm.svelte'
import { watched } from './watched.svelte.ts'

/** What the agent of a conversation made, until the person keeps it or not. See decision 0015. */
interface Props {
  api: FlabApi
  edits: Edits
  editor: Editor
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  /** The id of the conversation, and the folder of the tool. */
  id: string
  name: string
  tools: LocalTool[]
  /** The workspace that the person came from. */
  into?: { title: string; put(made: MadePanel): Promise<void> } | undefined
  /** `isShown`: it opened in the workspace, and otherwise the person is still here. */
  onKept(words: string, isShown: boolean): void
  onBack(): void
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
  name,
  tools,
  into,
  onKept,
  onBack,
}: Props = $props()

const ref = $derived<Ref>({ connection: 'local', kind: 'flab/conversation', id })
const record = untrack(() =>
  watched(api, (reader) => reader.read(ref) as Promise<Conversation>),
)
$effect(() => () => record.close())
const talk = $derived(record.value)
const shown = $derived(toolIn(talk, name))
const revision = $derived(shown?.revision)

// What there is to look at

let built = $state.raw<{ revision: number; made: Built }>()
/** Another preview stays on the screen while there is none of the newest one. */
let tool = $state.raw<LocalTool>()
let problem = $state<string>()
$effect(() => {
  const wanted = revision
  if (wanted === undefined) return
  let isOpen = true
  edits.previewOf(name, { conversation: { id, revision: wanted } }).then(
    (made) => {
      if (!isOpen) return
      problem = undefined
      built = { revision: wanted, made }
      if (made.tool) tool = made.tool
    },
    (error) => {
      if (isOpen) problem = String(error)
    },
  )
  return () => {
    isOpen = false
  }
})

// What it may do once it is kept

const saved = $derived(tools.find((one) => one.name === `local/${name}`))
const fresh = $derived(
  tool && shown && !shown.new ? newRights(tool, rightsNow(saved, adds), adds) : undefined,
)
/** Whether the preview runs, so that a part of it can be pointed at. */
let runs = $state(false)

// What the person does with it

let text = $state('')
let chosen = $state.raw<Chosen>()
let pointing = $state(false)
let busy = $state(false)
let failed = $state<string>()
let conflict = $state.raw<{ base: string | null; diff: string }>()
/** What fails in the preview, which only the person sees. */
let failures = $state.raw<Failure[]>([])
/** The revision that they asked the agent to repair, so that one press sends it once. */
let reported = $state<number>()

const isWorking = $derived(talk !== undefined && works(talk))
const isNewest = $derived(built?.revision === revision && Boolean(built?.made.tool))
const canKeep = $derived(isNewest && shown?.decided !== 'kept')
/** An older preview says nothing about the newest tool. */
const isBroken = $derived(isNewest && failures.length > 0)
const canRepair = $derived(isBroken && reported !== built?.revision)

/** Does one thing at a time, and says why it didn't work. */
async function doing(what: () => Promise<string | undefined>) {
  if (busy) return
  busy = true
  failed = undefined
  failed = await what().catch((error) => String(error))
  busy = false
}

const keep = (base: string | null = null) =>
  doing(async () => {
    if (!tool || !shown) return
    conflict = undefined
    const title = quoted(tool.title)
    const { inputs, selects, wide } = tool
    // By then the page may be gone, and what it was for with it.
    const place = into
    const of = { id, revision: shown.revision }
    const how = await editor.do({
      tool: name,
      edit: { do: 'take', conversation: of, base },
      title: shown.new ? `Add ${title} to your tools?` : `Change ${title}?`,
      yes: 'Keep it',
      about: `An agent wrote these files. Flab hasn’t judged what they do. ${inWords(tool, adds)}`,
    })
    if (how === 'no') return
    if (typeof how === 'object') {
      conflict = how
      return
    }
    const words = `${title} is in tools/${name}. You can take that back in its history.`
    try {
      await place?.put({ name, inputs, selects, wide, first: true })
    } catch (error) {
      return `${words} It couldn’t be put into “${place?.title}”: ${visibly(String(error))}`
    }
    onKept(words, place !== undefined)
  })

// They pressed for it beside the conversation, for this revision.
$effect(() => {
  if (canKeep && shown && takeKeep(id, name, shown.revision)) untrack(() => void keep())
})

const putAway = () =>
  doing(async () => {
    if (!shown) return
    const answer = await api.talks.putAway(id, name, shown.revision)
    if (answer.result !== 'done') return answer.reason ?? 'Flab didn’t answer.'
    onBack()
  })

/** The person sends this, as from the field of the conversation. */
async function say(words: string) {
  const answer = await api.talks.write(id, `About the tool ${name}: ${words}`, crypto.randomUUID())
  if (answer.result === 'done') return undefined
  return answer.reason ?? 'Flab didn’t answer, so nobody knows whether the agent got this.'
}

const ask = () =>
  doing(async () => {
    const why = await say(wishWith(text, chosen))
    if (why) return why
    text = ''
    chosen = undefined
  })

const repair = () =>
  doing(async () => {
    const of = built?.revision
    if (of === undefined) return
    const words = [
      `revision ${of} fails in its preview. Please repair it and show it again with show_tool.`,
      'You can’t see the preview, so show it once and say what you changed. I’ll look.',
    ].join(' ')
    const why = await say(`${words}\n\n${wordsOfFailures(failures)}`)
    if (why) return why
    reported = of
  })

const status = $derived.by(() => {
  if (talk?.open?.length) return 'The agent asks you something in the conversation.'
  if (isWorking) return 'The agent is working on it.'
  if (shown?.decided === 'kept') return 'You kept this.'
  if (shown?.decided === 'put_away') return 'You put this away. Flab still has it.'
  return 'It’s your turn.'
})
</script>

{#if record.problem !== undefined && !talk}
  <p class="note" role="alert">{visibly(String(record.problem))}</p>
{:else if talk && !shown}
  <p>This conversation has no such tool.</p>
{:else if shown}
  <div class="page">
    <div class="look">
      {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
      {#if built && built.made.mistakes.length > 0}
        <ul class="note" role="status">
          {#each built.made.mistakes as { message, fix } (message)}
            <li>{visibly(message)} {visibly(fix)}</li>
          {/each}
        </ul>
      {/if}
      {#if tool || !problem}
        <OpenPreview
          {api}
          of={id}
          {tool}
          title={shown.title}
          isNew={shown.new}
          waits={built ? 'There is nothing to show yet.' : 'Flab is building the preview.'}
          said={shown.decided === 'kept'
            ? 'What you kept, with your real data.'
            : 'A preview with your real data. It isn’t in your tools yet.'}
          tag={shown.decided === 'kept' ? 'Preview' : 'Preview, not kept'}
          {services}
          {theme}
          {adds}
          {product}
          bind:shown={runs}
          {pointing}
          onPointed={(found) => {
            pointing = false
            if (found) chosen = found
          }}
          onFailures={(found) => (failures = found)}
        />
      {/if}
    </div>

    <div class="talk">
      <p role="status"><strong>{status}</strong></p>
      {#if failed}<p class="note" role="alert">{visibly(failed)}</p>{/if}
      {#if conflict}
        <Conflict
          changes={conflict.diff}
          what="You changed the tool since the agent read it"
          theirs="Leave my tool as it is"
          mine="Put the agent’s over it"
          onReload={() => (conflict = undefined)}
          onOverwrite={() => keep(conflict?.base)}
        />
      {/if}
      {#if canRepair || shown.decided !== 'kept'}
        <div class="buttons">
          {#if canRepair}
            <button class="yes" aria-disabled={busy} onclick={repair}>Ask the agent to fix it</button>
          {/if}
          {#if shown.decided !== 'kept'}
            <button
              class={{ yes: !isBroken }}
              aria-disabled={!canKeep || busy}
              onclick={() => canKeep && keep()}
            >
              Keep it…
            </button>
          {/if}
          {#if !shown.decided}
            <button aria-disabled={busy} onclick={putAway}>Put it away</button>
          {/if}
        </div>
      {/if}
      {#if canRepair}
        <p class="quiet small">The error goes into the conversation, and only when you press.</p>
      {:else if isBroken}
        <p class="quiet small" role="status">The error is in the conversation now.</p>
      {/if}
      {#if shown.decided !== 'kept'}
        <p class="quiet small">
          {#if into}
            Its files go into tools/{name}, and it opens in “{into.title}”.
          {:else}
            Its files go into tools/{name}.
          {/if}
        </p>
      {/if}
      <div class="small may">
        <!-- There from the start, so that the field below stays where it is. -->
        <p>{tool ? inWords(tool, adds) : ''}</p>
        <Rights rights={rightsNow(tool, adds)} {fresh} onWithdraw={takesBack(api, tool)} />
      </div>
      <WishForm
        label="What else should change?"
        hint="This goes to the agent, into the conversation."
        yes="Send"
        bind:text
        bind:chosen
        bind:pointing
        canPoint={runs}
        {busy}
        onSend={ask}
      />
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
      grid-template-columns: minmax(0, 5fr) minmax(0, 2fr);
    }
  }

  .talk,
  .look {
    display: grid;
    gap: 14px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .may p {
    min-height: 2lh;
  }

  .yes {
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
</style>
