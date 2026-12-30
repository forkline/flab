<script lang="ts">
import type { ConversationSummary, Ref, RunSummary } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import AddedWaiting from './AddedWaiting.svelte'
import type { FlabApi, FlabTool, LocalTools } from './api.ts'
import type { Tool } from './board.svelte.ts'
import { asksFirst } from './host.ts'
import Panel from './Panel.svelte'
import ProblemList from './ProblemList.svelte'
import { requestIn, seesAgentsElsewhere } from './rights.ts'
import SharedList from './SharedList.svelte'
import type { Shareable } from './share.ts'
import { type Adds, titleOfKind } from './shared.ts'
import { extensionOf, nameIn } from './tools.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  adds: Adds
  own: FlabTool[]
  local: Watched<LocalTools>
  onOpen(tool: Tool): void
  onOpenThing(ref: Ref): void
  onLookAgain(): void
  /** Asks before it does something to a tool. Missing if nothing can be changed here. */
  onEdit: ((tool: Tool, edit: 'copy' | 'remove') => void) | undefined
  removed: { tools: string[]; blocked: string | null } | undefined
  /** The runs in which an agent makes a tool. */
  asked: RunSummary[]
  /** Takes back the yes to its commands, or to the servers that it opens pages of. */
  onWithdraw(tool: Tool, what: 'commands' | 'links'): void
}

const {
  api,
  adds,
  own,
  local,
  removed,
  asked,
  onOpen,
  onOpenThing,
  onLookAgain,
  onEdit,
  onWithdraw,
}: Props = $props()

const mine = $derived([
  ...own.filter(({ from }) => from !== 'flab'),
  ...(local.value?.tools ?? []).filter(({ from }) => from !== 'added'),
] as Tool[])
/** Those of somebody else. Nothing here offers them as the person's. */
const others = $derived((local.value?.tools ?? []).filter(({ from }) => from === 'added') as Tool[])
const folder = $derived(local.value?.folder)

/** The connectors of your Flab repository, which are yours to give away. */
let connectors = $state.raw<Shareable[]>([])
$effect(() => {
  // Read again when something in your repository changes.
  void local.value
  api.share?.list().then(
    (found) => {
      connectors = found.can.filter(({ kind }) => kind === 'connector')
    },
    () => {
      connectors = []
    },
  )
})

const talks = untrack(() =>
  watched(
    api,
    (reader) =>
      reader.list('flab/conversation', {
        connection: 'local',
        // The core's word for what to look for.
        kind: 'flab/makes',
        id: 'true',
      }) as Promise<ConversationSummary[]>,
  ),
)
onDestroy(() => talks.close())

interface Unfinished {
  to: string
  title: string
  state: string
  at: string
}
const states: Record<string, string> = {
  waiting: 'It’s your turn',
  unknown: 'It stopped half way',
}
/** What a conversation is at, or nothing if the person has kept or put away all that it made. */
function stateOf({ state, tools = [], closing }: ConversationSummary) {
  if (closing) return
  if (state === 'asking') return 'It’s your turn'
  if (state === 'working') return 'An agent works on it'
  if (tools.some(({ decided }) => !decided)) return 'Not kept yet'
  if (tools.length > 0) return
  return state === 'interrupted' ? 'It stopped half way' : 'No tool yet'
}
/** Those that aren't finished, the newest first. The runs are those from before. */
const open = $derived.by((): Unfinished[] => {
  const conversations = (talks.value ?? []).flatMap((one) => {
    const state = stateOf(one)
    const [tool] = (one.tools ?? []).filter(({ decided }) => !decided).slice(-1)
    const at = one.changed ?? one.started ?? ''
    return state ? [{ to: `make/${one.ref.id}`, title: tool?.title ?? one.title, state, at }] : []
  })
  const runs = asked
    .filter(({ state }) => state !== 'finished')
    .map(({ ref, title, state }) => ({
      to: `ask/${ref.id}`,
      title,
      state: states[state] ?? 'An agent works on it',
      at: '',
    }))
  return [...conversations.toSorted((a, b) => Date.parse(b.at) - Date.parse(a.at)), ...runs]
})
/** Somebody who asked often has some that they never went back to. */
const most = 5
let showsAll = $state(false)

/** Everything else happens with a press in the tool, or opens a form of Flab's. */
function isAsked(tool: Tool, action: string) {
  const added = adds.actions.find(({ name }) => name === action)
  if (added) return added.confirm || added.from !== tool.name
  return action === asksFirst
}

const all = ({ commands }: Tool) => (Object.keys(commands).length === 1 ? 'it' : 'them')
const opensOf = (tool: Tool): string[] => ('opens' in tool ? (tool.opens as string[]) : [])

const originalOf = (tool: Tool) => own.find(({ name }) => nameIn(name) === nameIn(tool.name))
const isMine = (tool: Tool) => tool.from !== 'flab' && tool.folder === `${folder}/${nameIn(tool.name)}`
const hasMine = (tool: Tool) => mine.some(({ name }) => nameIn(name) === nameIn(tool.name))

const named = (kinds: string[]) => kinds.map((kind) => titleOfKind(kind, adds)).join(', ')
/** Flab's own tools are part of Flab. For another one the person sees what reading connections means. */
const reads = ({ from, reads: kinds }: Tool) =>
  from === 'flab' || !kinds.includes('flab/connection')
    ? named(kinds)
    : [named(kinds.filter((kind) => kind !== 'flab/connection')), seesAgentsElsewhere]
        .filter(Boolean)
        .join('. ')
const added = (tool: Tool) => ({
  kinds: adds.kinds.filter(({ from }) => from === tool.name).map(({ name }) => name),
  actions: adds.actions
    .filter(({ from }) => from === tool.name)
    .map(({ name, title }) => `${title} (${name})`),
})
const asks = (tool: Tool) =>
  tool.requests
    .map((action) => requestIn(action) + (isAsked(tool, action) ? ', after Flab asks you' : ''))
    .join('; ')

const description = `kind: tool
title: My runs
reads: [flab/run]`

const code = `import { connect } from '@forkline/flab-tool'

const flab = await connect()
document.body.append('It works')`
</script>

{#snippet list(tools: Tool[])}
  <ul class="flab-aligned">
    {#each tools as tool (tool.name)}
      <li>
        <h3>{tool.title}</h3>
        <button class="flab-act" aria-label="Open {tool.title}" onclick={() => onOpen(tool)}>Open</button>
        <dl>
          {#if tool.from === 'added'}
            <dt>From</dt>
            <dd><code>{extensionOf(tool.name)}</code>, somebody else’s</dd>
          {:else}
            <dt>Folder</dt>
            <dd><code>{tool.folder ?? nameIn(tool.name)}</code></dd>
          {/if}
          {#if tool.version !== null}
            <dt>Reads</dt>
            <dd>{reads(tool) || 'Nothing from Flab'}</dd>
            {#if tool.writes.length > 0}
              <dt>Writes</dt>
              <dd>{named(tool.writes)}</dd>
            {/if}
            {#if tool.requests.length > 0}
              <dt>May</dt>
              <dd>{asks(tool)}</dd>
            {/if}
            {#if added(tool).kinds.length > 0}
              <dt>Kinds</dt>
              <dd>{added(tool).kinds.join(', ')}</dd>
            {/if}
            {#if added(tool).actions.length > 0}
              <dt>Actions</dt>
              <dd>{added(tool).actions.join(', ')}</dd>
            {/if}
            {#if tool.events.length > 0}
              <dt>Tells</dt>
              <dd>{tool.events.join(', ')}</dd>
            {/if}
            {#if tool.listens.length > 0}
              <dt>Hears</dt>
              <dd>{tool.listens.join(', ')}</dd>
            {/if}
            {#if Object.keys(tool.commands).length > 0}
              <dt>Runs</dt>
              <dd class="command">
                {#each Object.entries(tool.commands) as [name, text] (name)}
                  <code>{visibly(text)}</code>
                {/each}
                {#if tool.from === 'added'}
                  <span class="quiet">Your yes for the extension counts for {all(tool)}.</span>
                {:else if tool.allowed?.length}
                  <span class="quiet">
                    You allowed {tool.allowed.length < Object.keys(tool.commands).length
                      ? tool.allowed.map(visibly).join(', ')
                      : all(tool)}.
                  </span>
                  <button aria-label="Don’t allow the commands of {tool.title} any more" onclick={() => onWithdraw(tool, 'commands')}>
                    Don’t allow {all(tool)} any more
                  </button>
                {:else}
                  <span class="quiet">Flab asks you once, before the first one runs.</span>
                {/if}
              </dd>
            {/if}
            {#if opensOf(tool).length > 0}
              <dt>Opens</dt>
              <dd class="command">
                <span>Links to {opensOf(tool).map(visibly).join(', ')}, with your press in it.</span>
                <button aria-label="Ask again before {tool.title} opens links" onclick={() => onWithdraw(tool, 'links')}>
                  Ask me again
                </button>
              </dd>
            {/if}
          {/if}
        </dl>
        {#if tool.original && tool.from !== 'flab'}
          <p class="quiet">
            Your copy of Flab’s tool. It takes the place of the original in the workspaces.
            {#if originalOf(tool)?.original !== tool.original}
              The original is a newer one by now. Your copy stays as it is. To get the new one, go
              back to the original and copy it again.
            {/if}
          </p>
        {/if}
        {#if onEdit}
          <div class="actions">
            {#if isMine(tool)}
              <a class="button" href="#tools/change/{nameIn(tool.name)}" aria-label="Ask an agent to change {tool.title}">Ask for a change</a>
              {#if tool.panel}
                <a class="button" href="#tools/edit/{nameIn(tool.name)}" aria-label="Change {tool.title}">Change</a>
              {:else if tool.version === null}
                <a class="button" href="#tools/edit/{nameIn(tool.name)}" aria-label="Look at the file of {tool.title}">Look at the file</a>
              {/if}
              <a class="button" href="#tools/history/{nameIn(tool.name)}" aria-label="History of {tool.title}">History</a>
              {#if api.share}
                <a class="button" href="#tools/share/tools/{nameIn(tool.name)}" aria-label="Share {tool.title}">Share</a>
              {/if}
              <button
                aria-label={tool.original ? `Back to the original of ${tool.title}` : `Remove ${tool.title}`}
                onclick={() => onEdit(tool, 'remove')}
              >
                {tool.original ? 'Back to the original' : 'Remove'}
              </button>
            {:else if tool.from === 'flab' && tool.original}
              {#if hasMine(tool)}
                <p class="quiet">You have a tool of your own with this name.</p>
              {:else}
                <button aria-label="Make your own copy of {tool.title}" onclick={() => onEdit(tool, 'copy')}>
                  Make your own copy
                </button>
              {/if}
            {/if}
          </div>
        {/if}
        {#if tool.problems?.length}
          <div class="mistakes">
            <p>
              {tool.version === null
                ? 'It doesn’t work yet.'
                : 'The last change doesn’t work yet. Flab uses the last version that did.'}
            </p>
            <ProblemList problems={tool.problems} />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="lists">
  <div class="whole"><AddedWaiting /></div>
  <Panel title="Your tools">
    <div class="content">
      {#if local.problem !== undefined}
        <p class="mistakes" role="status">{String(local.problem)}</p>
      {/if}
      {#if local.value?.problems.length}
        <div class="mistakes"><ProblemList problems={local.value.problems} /></div>
      {/if}
      {#if onEdit && folder}
        {#if removed?.blocked}
          <p class="mistakes" role="status">Flab can’t change your tools right now: {visibly(removed.blocked)}</p>
        {/if}
        <div class="actions">
          <a class="button main" href="#tools/ask">Ask an agent</a>
          <a class="button" href="#tools/new">Make a panel</a>
        </div>
        {#if open.length > 0}
          <section aria-label="What you asked for">
            <h3>What you asked for</h3>
            <ul class="removed flab-aligned">
              {#each showsAll ? open : open.slice(0, most) as { to, title, state } (to)}
                <li>
                  <a href="#tools/{to}">{visibly(title)}</a>
                  <span class="quiet flab-act">{state}</span>
                </li>
              {/each}
            </ul>
            {#if open.length > most && !showsAll}
              <button onclick={() => (showsAll = true)}>Show all {open.length}</button>
            {/if}
          </section>
        {/if}
      {/if}
      {@render list(mine)}
      {#if removed?.tools.length}
        <section aria-label="Removed tools">
          <h3>Removed</h3>
          <ul class="removed flab-aligned">
            {#each removed.tools as name (name)}
              <li>
                <code>tools/{visibly(name)}</code>
                <a class="flab-act" href="#tools/history/{encodeURIComponent(name)}" aria-label="History of {name}">History</a>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if local.value && !folder && mine.length === 0}
        {#if api.ready}
          <p class="flab-beside">
            <span>Your tools are in your Flab repository, and Flab has none that it can use yet.</span>
            <a href="#settings/repository">Open Settings</a>
          </p>
        {:else}
          <p>
            Your tools are in your Flab repository, and Flab doesn’t know where that is. Write its
            folder as <code>flab_repository</code> into settings.json in Flab’s data folder.
          </p>
        {/if}
      {:else if folder}
        <details open={mine.length === 0}>
          <summary>Make a tool with code</summary>
          <p>
            A tool is a folder with two files. Make a folder with any name in
            <code>{folder}</code>, and put these into it. It appears here when you save.
          </p>
          <h4>extension.yaml</h4>
          <pre>{description}</pre>
          <h4>main.ts</h4>
          <pre>{code}</pre>
        </details>
      {/if}
      <button class="again" onclick={onLookAgain}>Look again</button>
    </div>
  </Panel>
  <div class="lists shared">
    <SharedList {api} {adds} onOpen={onOpenThing} />
    <Panel title="Connections">
      <div class="content">
        <p>GitHub, Forgejo and Forkline are connected in Settings.</p>
        <p><a class="button" href="#settings/connections">Open Connections</a></p>
        {#if connectors.length > 0}
          <h3>Your connectors</h3>
          <ul class="removed flab-aligned">
            {#each connectors as { what, title } (what)}
              <li>
                <span>{visibly(title)} <code>{visibly(what)}</code></span>
                <a class="flab-act" href="#tools/share/{what}" aria-label="Share {visibly(title)}">Share</a>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </Panel>
    <Panel title="Journal">
      <div class="content">
        <p>Every action of a tool that somebody asked for, and how it ended.</p>
        <p><a class="button" href="#tools/journal">What was asked for</a></p>
      </div>
    </Panel>
  </div>
  {#if api.added}
    <Panel title="From others">
      <div class="content">
        <p>Tools, panels and connectors that somebody else wrote.</p>
        <p><a class="button" href="#tools/others">Add or change them</a></p>
        {#if others.length > 0}{@render list(others)}{/if}
      </div>
    </Panel>
  {/if}
  <Panel title="From Flab">
    <div class="content">{@render list(own.filter(({ from }) => from === 'flab'))}</div>
  </Panel>
</div>

<style>
  .flab-beside a {
    display: inline-block;
    min-height: 44px;
    align-content: center;
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  .lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(340px, 100%), 1fr));
    align-items: start;
    gap: var(--flab-space-gap);
  }

  .whole {
    grid-column: 1 / -1;
  }

  .whole:not(:has(*)) {
    display: none;
  }

  .shared {
    grid-template-columns: minmax(0, 1fr);
  }

  .content {
    display: grid;
    gap: 14px;
    padding: 14px var(--flab-space-panel);
  }

  ul {
    display: grid;
    row-gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    row-gap: 6px;
    min-width: 0;
  }

  li + li {
    padding-top: 14px;
    border-top: 1px solid var(--flab-line);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .actions:not(:has(*)) {
    display: none;
  }

  .button {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 19px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-quiet);
    color: var(--flab-text);
    font-weight: 600;
    text-decoration: none;
  }

  .button:hover {
    box-shadow: inset 0 0 0 1px var(--flab-text-quiet);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .removed {
    row-gap: 0;
  }

  .removed li {
    min-height: 44px;
    padding: 0;
    border: 0;
  }

  .removed a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: inherit;
  }

  h3,
  h4 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin: 0;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }

  .command {
    display: grid;
    justify-items: start;
    gap: 2px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
  }

  .mistakes {
    display: grid;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  summary {
    min-height: 44px;
    font-weight: 600;
    line-height: 44px;
    cursor: pointer;
  }

  details {
    min-width: 0;
  }

  h4 {
    margin-top: 12px;
  }

  pre {
    margin: 6px 0 0;
    padding: 10px 12px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .again {
    justify-self: start;
  }
</style>
