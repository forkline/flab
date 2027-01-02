<script lang="ts">
/**
 * The large side beside a conversation: a workspace in the making. A single tool is one with one
 * panel, which fills it. When a second panel comes, it is on the same board, so nothing loads again.
 * See decisions 0015 and 0099.
 */
import type { Conversation, Product } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Edits, FileWorkspace, FlabApi, LocalTool, MadePanel } from './api.ts'
import type { Chosen } from './asked.ts'
import { Board, type Opened } from './board.svelte.ts'
import DraftBar from './DraftBar.svelte'
import { Drafting } from './drafting.svelte.ts'
import type { Editor } from './editor.svelte.ts'
import { goTo } from './go-to.ts'
import { panelsIn } from './layout.ts'
import type { Boards } from './making-board.ts'
import type { Wired } from './Preview.svelte'
import type { Services } from './Slot.svelte'
import Stage from './Stage.svelte'
import type { Adds } from './shared.ts'
import { visibly } from './visibly.ts'
import WorkspaceView from './WorkspaceView.svelte'
import type { Workspace } from './workspaces.ts'

interface Props {
  api: FlabApi
  edits: Edits
  editor: Editor
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  boards: Boards
  /** The id of the conversation, for which this is made anew. */
  id: string | undefined
  talk: Conversation | undefined
  /** The folder of the tool that is shown while there is no workspace. */
  name: string
  tools: LocalTool[]
  current: LocalTool | undefined
  places: { id: string; title: string; put(made: MadePanel): Promise<void> }[]
  isNarrow: boolean
  pointing: boolean
  canPoint: boolean
  onPointed(chosen: Chosen | undefined): void
  onChoose(name: string): void
  onKept(words: string): void
}

let {
  api,
  edits,
  editor,
  services,
  theme,
  adds,
  product,
  boards,
  id,
  talk,
  name,
  tools,
  current,
  places,
  isNarrow,
  pointing,
  canPoint = $bindable(),
  onPointed,
  onChoose,
  onKept,
}: Props = $props()

const board = new Board([])
/** In the page. It is no address, and nothing is kept under it. */
const key = untrack(() => `in the making ${id}`)
const drafting = untrack(() =>
  id ? new Drafting({ api, id, talk: () => talk, tools: () => boards.tools, show }) : undefined,
)
const draft = $derived(drafting?.draft)
const panels = $derived(panelsIn(draft?.columns ?? []))
let workspace = $state.raw<Workspace>()

/** The tool that is the only one, and nothing was arranged. */
const alone = $derived.by(() => {
  if (!name) return
  if (draft?.name || panels.length > 1 || (panels[0] && !panels[0].shown)) return
  return name
})
const one = (tool: string): FileWorkspace => ({
  name: key,
  title: tool,
  columns: [
    { panels: [{ id: tool, tool: `local/${tool}`, height: 1, inputs: {}, key: '', opened: true }] },
  ],
  problems: [],
  revision: `one ${tool}`,
  wiring: `one ${tool}`,
})

function layoutNow(): FileWorkspace | undefined {
  if (!drafting || !draft || panels.length === 0) return name ? one(name) : undefined
  const { turn, columns, phone = [], flows, joined } = draft
  const server = { name: key, turn, base: 'draft', columns, phone, before: draft.can_undo }
  const yours = drafting.arranger.yoursFor(key, server) ?? server
  const revision = `draft ${yours.turn}`
  return {
    name: key,
    columns: yours.columns ?? columns,
    phone: yours.phone ?? phone,
    ...(flows && { flows }),
    ...(joined && { joined }),
    problems: [],
    revision,
    wiring: revision,
  }
}

function show() {
  const layout = layoutNow()
  if (!layout) {
    workspace = undefined
    return
  }
  // It has another id in the workspace than alone, also when the first step is undone.
  board.rename(panelsIn(layout.columns))
  board.about = boards.about
  board.repository = boards.repository
  for (const panel of panelsIn(layout.columns))
    panel.opened ||= drafting?.opened.includes(panel.id) ?? false
  board.apply(layout, drafting?.toolsFrom(boards.tools) ?? boards.tools)
  const mine = draft?.name ? boards.find(draft.name)?.settings : undefined
  const settings = Object.fromEntries(
    panels.map(({ id, draft_settings }) => [id, { ...mine?.[id], ...draft_settings }]),
  )
  const { columns, phone = [], revision: base } = layout
  const turn = draft?.turn ?? 0
  workspace = {
    id: key,
    title,
    note: '',
    icon: '',
    tools: [],
    layout,
    base: layout,
    settings,
    yours: { name: key, turn, base, columns, phone },
  }
}
$effect(() => {
  void [draft, name, drafting?.opened, boards.tools, boards.about, boards.repository]
  untrack(show)
})

// What the workspace is now, so that “Keep” says whether it takes the place of something else.
const mineNow = $derived.by(() => {
  const mine = draft?.name ? boards.find(draft.name) : undefined
  return mine && `${mine.base?.revision} ${mine.yours?.turn}`
})
$effect(() => {
  if (mineNow) untrack(() => void drafting?.read())
})

/** The person's own words for it count before the agent's. */
let ownTitle = $state<string>()
const usualTitle = $derived(
  draft?.title ?? talk?.tools?.[0]?.title ?? talk?.title ?? 'New workspace',
)
const title = $derived(ownTitle ?? usualTitle)
const isArranging = $derived(drafting?.arranger.on === key)

function keep() {
  const base = draft?.name ? boards.find(draft.name) : undefined
  // What yours is built on, as when it is arranged by hand.
  const from = base?.yours?.columns ? base.yours.base : base?.base?.revision
  void drafting?.keep(from, draft?.name ? undefined : title).then(toTitle)
}
let head = $state<HTMLElement>()
/** The button that did it is gone, so the keyboard goes to the name of what was kept. */
async function toTitle() {
  if (!drafting?.isKept) return
  await tick()
  goTo(head?.querySelector<HTMLElement>('.title'), document.activeElement?.closest('fieldset'))
}

/** Tools of the conversation that are there to be pointed at, by panel. */
const runs = $state<Record<string, boolean>>({})
$effect.pre(() => {
  if (workspace) canPoint = Object.values(runs).some(Boolean) && !isArranging
})

const folderOf = (slot: Opened) => (slot.panel?.tool ?? '').replace('local/', '')
const isMade = (slot: Opened) =>
  slot.panel?.tool === `local/${alone}` || drafting?.revisionOf(slot.panel?.tool) !== undefined
</script>

{#snippet stage(tool: string, slot: Opened | undefined, wired: Wired | undefined)}
  <Stage
    {api}
    {edits}
    {editor}
    {services}
    {theme}
    {adds}
    {product}
    {talk}
    name={tool}
    {tools}
    {current}
    {places}
    {pointing}
    bind:canPoint={
      () => runs[tool] ?? false,
      (can) => {
        if (slot) runs[tool] = can
        else canPoint = can
      }
    }
    {onPointed}
    {onChoose}
    {onKept}
    revision={drafting?.revisionOf(`local/${tool}`)}
    onRedo={alone && draft?.can_redo ? () => void drafting?.redo() : undefined}
    onBuilt={(built, revision) => drafting?.took(built, revision)}
    panel={slot && wired && !alone
      ? { id: slot.id, mark: drafting?.markOf(slot.panel?.id), wired, onMenu: () => boards.onMenu(board, slot) }
      : undefined}
  />
{/snippet}

{#snippet panel(slot: Opened, wired: Wired)}
  {@render stage(folderOf(slot), slot, wired)}
{/snippet}

{#snippet heading(arrange: (() => void) | undefined)}
  {#if draft && !alone}
    <div class="head" bind:this={head}>
      {#if draft.name}
        <h2 class="title panel-title" tabindex="-1">{visibly(title)}</h2>
      {:else}
        <!-- It can have another title until it is kept. -->
        <input
          class="title panel-title"
          aria-label="Title of the workspace"
          maxlength="80"
          size={Math.max(6, title.length)}
          value={title}
          onchange={({ currentTarget }) => (ownTitle = currentTarget.value.trim() || undefined)}
        >
      {/if}
      <!-- On a phone it is in the row with the names of the panels. -->
      {#if arrange && !isNarrow}<button class="arrange" onclick={arrange}>Arrange</button>{/if}
    </div>
  {/if}
{/snippet}

{#snippet bar()}
  {#if drafting && draft && !alone}
    <!-- “Kept” can be here before the list of workspaces, and a link would lead to Today then. -->
    <DraftBar
      {drafting}
      isListed={places.some(({ id }) => id === draft.kept?.name)}
      onKeep={keep}
    />
  {/if}
{/snippet}

<section class="made" aria-label="What it makes">
  {#if workspace}
    <WorkspaceView
      {workspace}
      {board}
      {services}
      {theme}
      phone={isNarrow}
      {heading}
      below={bar}
      draft={{
        markOf: (slot) => (alone ? undefined : drafting?.markOf(slot.panel?.id)),
        isMade,
        panel,
        touched: drafting?.touched ?? [],
        onChanged: () => void drafting?.arrange(board.arrangement()),
      }}
      onOpenIt={async (key) => drafting?.open(key)}
      onUse={() => {}}
      isPutAway={false}
      onSave={undefined}
      onBack={() => {}}
      onUndo={() => {}}
      onDifference={() => {}}
      onPutBack={() => {}}
      onNewWork={() => {}}
      onCommands={services.onCommands}
      onMenu={(slot) => boards.onMenu(board, slot)}
      arranger={alone ? undefined : drafting?.arranger}
      tools={boards.tools}
      {adds}
    />
  {:else}
    {@render stage(name, undefined, undefined)}
    {#if draft?.can_redo}{@render bar()}{/if}
  {/if}
</section>

<style>
  .made {
    display: flex;
    flex-direction: column;
    gap: var(--flab-space-gap);
    min-width: 0;
    min-height: 0;
  }

  .made > :global(.stage) {
    flex: 1;
  }

  /* In the line of the page's title, so that nothing moves when a tool becomes a workspace. */
  .head {
    position: absolute;
    right: 0;
    bottom: calc(100% + var(--flab-space-gap));
    left: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    height: 36px;
  }

  .title {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  input.title {
    min-height: 36px;
    margin-left: -9px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--flab-shape-item);
    background: none;
    color: inherit;
    field-sizing: content;
  }

  input.title:is(:hover, :focus) {
    border-color: var(--flab-line);
    background: var(--flab-panel);
  }

  .arrange {
    min-height: 36px;
    margin-left: auto;
  }

  @media (width < 760px) {
    .made {
      gap: 8px;
    }

    .head {
      position: static;
      height: auto;
    }

    input.title {
      min-height: 44px;
      margin-left: 0;
    }
  }
</style>
