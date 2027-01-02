<script lang="ts">
import type { Product, Ref, RunSummary } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { getContext, tick, untrack } from 'svelte'
import AddedPage from './AddedPage.svelte'
import AskedTool from './AskedTool.svelte'
import type { Adding } from './added.svelte.ts'
import { type Choices, type Draft, type FlabApi, type FlabTool, type LocalTools, type MadePanel, NoReply } from './api.ts'
import { copyOf, type Tool } from './board.svelte.ts'
import EditPlan from './EditPlan.svelte'
import { Editor, type Wish } from './editor.svelte.ts'
import Journal from './Journal.svelte'
import MadeTool from './MadeTool.svelte'
import MakeTool from './MakeTool.svelte'
import type { Boards } from './making-board.ts'
import { makes } from './making-place.ts'
import PanelPage from './PanelPage.svelte'
import ProblemList from './ProblemList.svelte'
import { takeSeed } from './panel-seed.ts'
import SharePage from './SharePage.svelte'
import type { Services } from './Slot.svelte'
import { type Adds, titleOfKind } from './shared.ts'
import ThingHistory from './ThingHistory.svelte'
import ToolHistory from './ToolHistory.svelte'
import ToolList from './ToolList.svelte'
import { nameIn } from './tools.ts'
import { quoted, visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  /** What the address says after `#tools/`. */
  path: string[]
  own: FlabTool[]
  local: Watched<LocalTools>
  adds: Adds
  services: Services
  theme: Theme
  product: Product | undefined
  /** The runs in which an agent makes a tool. */
  asked: RunSummary[]
  onOpen(tool: Tool): void
  onOpenThing(ref: Ref): void
  onSaid(words: string): void
  /** Whether Flab answers. */
  live: boolean
  /** Another page takes the place of this one, so going back leads to the one before both. */
  onReplace(path: string[]): void
  /** The conversation that was opened here, maybe with the place in it to go to. */
  sought: Ref | undefined
  /** The workspaces that a tool can go into once it is kept. */
  places: { id: string; title: string; put(made: MadePanel): Promise<void> }[]
  boards: Boards
  /** The workspace that the form makes a panel for, if it was opened from one. */
  into?:
    | {
        id: string
        title: string
        put(made: MadePanel): Promise<void>
        kept(unsaved: boolean): void
      }
    | undefined
}

/** Everything in the Tools workspace: the lists, the form for panels and the histories. */
const {
  api,
  path,
  own,
  local,
  adds,
  services,
  theme,
  product,
  asked,
  onOpen,
  onOpenThing,
  onSaid,
  live,
  onReplace,
  sought,
  places,
  boards,
  into,
}: Props = $props()

const adding = getContext<Adding | undefined>('adding')
const edits = untrack(() => api.edits)
const editor = untrack(() => (edits ? new Editor(edits.edit) : undefined))
const removed = untrack(() =>
  watched(api, async (reader) => {
    // Read again when something about a tool changes.
    await reader.tools()
    return edits?.removed()
  }),
)

const page = $derived(path[0] ?? '')
const name = $derived(path[1] ?? '')
/** The tool of the person that the address names. */
const mine = $derived(local.value?.tools.find((tool) => tool.name === `local/${name}`))
const thing = $derived<Ref | undefined>(
  page === 'thing' && path.length === 4
    ? { connection: 'local', kind: `${path[1]}/${path[2]}`, id: path[3] as string }
    : undefined,
)
const title = $derived.by(() => {
  if (page === 'new') return 'Make a panel'
  if (page === 'ask') return 'What you asked for'
  if (page === 'made') return 'What the agent made'
  if (page === 'edit') return `Change tools/${visibly(name)}`
  if (page === 'history') return `History of tools/${visibly(name)}`
  if (page === 'journal') return 'What was asked for'
  if (page === 'others') return 'Extensions of others'
  if (page === 'share') return `Share ${visibly(path.slice(1).join('/'))}`
  if (thing) return `History of the ${titleOfKind(thing.kind, adds).toLowerCase()} ${visibly(thing.id)}`
})

/** A conversation, and what it makes beside it. It is the same one before and after it begins. */
const isMaking = $derived(edits !== undefined && makes(path))
const talkTool = $derived.by(() => {
  const flabs = own.find((tool) => tool.name === 'flab/conversation')
  return flabs && (copyOf(flabs, (local.value?.tools ?? []) as Tool[]) ?? flabs)
})

let heading = $state<HTMLElement>()
let before = ''
$effect(() => {
  const now = path.join('/')
  if (now === before) return
  before = now
  void tick().then(() => heading?.focus())
})

/** What the form begins with. Reading it again begins again. */
let turn = $state(0)
let form = $state.raw<{ key: string; file: Draft; choices: Choices }>()
let problem = $state<string>()
const wanted = $derived(page === 'new' ? 'new' : page === 'edit' ? `edit ${name}` : undefined)
$effect(() => {
  const [key, tool] = [wanted && `${wanted} ${turn}`, name]
  form = undefined
  problem = undefined
  if (!key || !edits) return
  let isOpen = true
  const file = page === 'new' ? newFile() : edits.draft(tool)
  Promise.all([file, edits.choices()]).then(
    ([file, choices]) => {
      if (isOpen) form = { key, file, choices }
    },
    (error) => {
      if (isOpen) problem = String(error)
    },
  )
  return () => {
    isOpen = false
  }
})

const newFile = async (): Promise<Draft> => ({
  there: false,
  text: null,
  base: null,
  draft: takeSeed(),
  problems: [],
  code: false,
  blocked: (await edits?.removed())?.blocked ?? null,
})

/** Shows the plan first. Then the list says what is there. */
async function run(wish: Wish, words: string, then?: string) {
  try {
    const how = await editor?.do(wish)
    if (how === 'done') {
      onSaid(words)
      api.lookAgain()
      if (then !== undefined) location.hash = then
    } else if (how === 'same') onSaid('Nothing was different, so nothing changed.')
  } catch (error) {
    const before = error instanceof NoReply ? '' : 'That didn’t work. '
    onSaid(`${before}${visibly(String(error))}`)
  }
}

function change(tool: Tool, edit: 'copy' | 'remove') {
  const folder = nameIn(tool.name)
  // Until a copy has been built for the first time, only its folder is known.
  const original = tool.original && own.find(({ name }) => nameIn(name) === folder)
  const title = quoted(tool.version ? tool.title : (original || tool).title)
  if (edit === 'copy') {
    const about =
      'The copy is a tool of yours. You can change everything in it, and it takes the place of Flab’s tool in the workspaces. Flab asks you once for its commands and for each server that it opens links to, as for every tool that didn’t come with Flab. When Flab brings a newer version of its tool, your copy stays as it is.'
    const wish = { tool: folder, edit: { do: 'copy' }, title: `Make your own copy of ${title}?`, yes: 'Make the copy', about } as const
    return run(wish, `Your copy of ${title} is in tools/${folder}.`)
  }
  const isCopy = tool.original !== undefined
  const wish: Wish = {
    tool: folder,
    edit: { do: 'remove' },
    title: isCopy ? `Go back to Flab’s own ${title}?` : `Remove ${title}?`,
    yes: isCopy ? 'Remove my copy' : 'Remove it',
    about: isCopy
      ? 'This removes the files of your copy, and Flab’s own tool takes its place again. What the tool stored stays.'
      : 'This removes the files of the tool. What it stored stays, and so do the things that it shared.',
  }
  return run(wish, isCopy ? `${title} is Flab’s own again. Your copy is in the history of tools/${folder}.` : `Removed ${title}. You can bring it back in its history.`)
}
</script>

{#if page === ''}
  <ToolList
    {api}
    {own}
    {local}
    {adds}
    {onOpen}
    {onOpenThing}
    removed={removed.value}
    {asked}
    onEdit={edits && change}
    onLookAgain={() => api.lookAgain()}
    onWithdraw={(tool, what) => {
      const [command = ''] = Object.keys(tool.commands)
      if (what === 'links') void api.links?.withdraw(tool.name)
      else void api.commands.withdraw(tool.name, command)
    }}
  />
{:else if isMaking && edits && editor && talkTool}
  {#if page === 'change' && local.value && !mine}
    <p>There is no tool in tools/{visibly(name)}.</p>
  {:else}
    <MakeTool
      {api}
      {edits}
      {editor}
      {services}
      {theme}
      {adds}
      {product}
      {talkTool}
      id={page === 'make' ? name : undefined}
      {sought}
      change={page === 'change' ? name : undefined}
      tools={local.value?.tools ?? []}
      hasPlace={local.value && local.value.folder !== undefined && local.value.folder !== null}
      {places}
      {boards}
      {live}
      onTalk={(conversation) => onReplace(conversation ? ['make', conversation.id] : ['ask'])}
      onKept={() => api.lookAgain()}
    />
  {/if}
{:else}
  <nav aria-label="Back">
    {#if into}<a href="#{into.id}">Back to “{into.title}”</a>{:else}<a href="#tools">All tools</a>{/if}
  </nav>
  <h2 bind:this={heading} class="panel-title" tabindex="-1">{title ?? 'There is no such page'}</h2>
  {#if page === 'others'}
    {#if adding}
      <AddedPage {adding} />
    {:else}
      <p>The sample data has no extensions of others.</p>
    {/if}
  {:else if page === 'share'}
    {#if api.share}
      {#key path.join('/')}<SharePage share={api.share} wanted={path.slice(1).join('/')} />{/key}
    {:else}
      <p>The sample data has nothing to share.</p>
    {/if}
  {:else if page === 'journal'}
    <Journal {api} {adds} {onOpenThing} />
  {:else if thing}
    {#key path.join('/')}<ThingHistory {api} {thing} />{/key}
  {:else if !edits}
    <p>Tools can’t be changed with the sample data.</p>
  {:else if page === 'ask' && name && editor}
    {#key name}
      <AskedTool
        {api}
        {edits}
        {editor}
        {services}
        {theme}
        {adds}
        {product}
        id={name}
        tools={local.value?.tools ?? []}
        onOpenRun={onOpenThing}
        onKept={(words) => {
          onSaid(words)
          api.lookAgain()
          location.hash = 'tools'
        }}
      />
    {/key}
  {:else if page === 'made' && editor}
    {#key path.join('/')}
      <MadeTool
        {api}
        {edits}
        {editor}
        {services}
        {theme}
        {adds}
        {product}
        id={name}
        name={path[2] ?? ''}
        tools={local.value?.tools ?? []}
        {into}
        onKept={(words, isShown) => {
          onSaid(words)
          api.lookAgain()
          if (!isShown) location.hash = 'tools'
        }}
        onBack={() => {
          location.hash = into?.id ?? 'tools'
        }}
      />
    {/key}
  {:else if page === 'history'}
    {#key name}
      <ToolHistory
        {api}
        {edits}
        tool={name}
        onGoBack={({ commit, message }) =>
          run(
            {
              tool: name,
              edit: { do: 'go_back', commit },
              title: `Go back to ${quoted(message)}?`,
              yes: 'Go back to this',
            },
            `tools/${name} is as it was at ${commit.slice(0, 7)}.`,
          )}
      />
    {/key}
  {:else if problem}
    <p class="note" role="alert">{visibly(problem)}</p>
  {:else if form && editor}
    {#if page === 'edit' && !form.file.there}
      <p>There is no tool in tools/{visibly(name)}.</p>
    {:else if form.file.code}
      <p>
        This tool is code, so you change its files in your editor, or
        <a href="#tools/change/{encodeURIComponent(name)}">ask an agent for a change</a>. Flab shows it
        when you save. In its
        <a href="#tools/history/{encodeURIComponent(name)}">history</a> you can go back to the panel, if
        it was one.
      </p>
    {:else if page === 'edit' && !form.file.draft}
      <p>The form can’t read this file. Correct it in your editor first.</p>
      <div class="note"><ProblemList problems={form.file.problems} /></div>
      <pre>{visibly(form.file.text ?? '')}</pre>
    {:else}
      {#key `${form.key} ${into?.id ?? ''}`}
        <PanelPage
          {api}
          {edits}
          {editor}
          {services}
          {theme}
          {adds}
          {product}
          choices={form.choices}
          file={form.file}
          tool={page === 'new' ? '' : name}
          {into}
          tools={local.value?.tools ?? []}
          onReload={() => turn++}
          onDone={(words) => {
            onSaid(words)
            api.lookAgain()
            location.hash = 'tools'
          }}
        />
      {/key}
    {/if}
  {/if}
{/if}

{#if editor?.open}
  <EditPlan
    {...editor.open.wish}
    plan={editor.open.plan}
    isNew={editor.open.isNew}
    onAgree={editor.agree}
    onClose={editor.close}
  />
{/if}

<style>
  nav {
    display: flex;
    gap: 16px;
  }

  nav a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: inherit;
  }

  h2 {
    overflow-wrap: anywhere;
    /* It only gets the focus so that a screen reader says where you are. */
    outline: none;
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  pre {
    margin: 0;
    padding: 10px 12px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }
</style>
