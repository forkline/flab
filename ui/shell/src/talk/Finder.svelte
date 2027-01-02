<script lang="ts">
/**
 * All conversations: finding words in them, and removing the copy of one or all of it. It is Flab's
 * own part of the page, over everything, so no tool reaches it, and nothing goes until the person
 * presses the button that says so. Everything that it quotes was written by a person or an engine,
 * and stays apart from Flab's own words. See `docs/decisions/0088-finding-and-deleting.md`.
 */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { onDestroy, tick, untrack } from 'svelte'
import { modal } from '../hands.ts'
import { when } from '../shared.ts'
import { exactly, untitled, visibly } from '../visibly.ts'
import { becameOf } from './removing.ts'
import type { TalkServices } from './services.ts'
import type { Found, How, LeftOver, Removal } from './source.ts'
import { Steady } from './steady.svelte.ts'
import { sizeOf, whoWrote } from './words.ts'

interface Props {
  services: TalkServices
  /** Begins with what would be lost of this one. */
  ask?: { id: string; how: How } | undefined
  /** Begins with a search for these. */
  words?: string
  /** The one that is shown behind it. */
  shown: string | undefined
  /** `null` is the form for a new one. */
  onShow(conversation: Ref | null): void
  onClose(): void
}

const { services, ask, words = '', shown, onShow, onClose }: Props = $props()
const { talks, drafts, forms } = untrack(() => services)

const me = Symbol('finder')
forms.add(me)
onDestroy(() => forms.delete(me))

let dialog = $state<HTMLDialogElement>()
/** What is said after something was done, or didn't work. */
let notice = $state('')
let problem = $state('')

// The list

let all = $state.raw<ConversationSummary[]>()
let allMore = $state(false)
let left = $state.raw<LeftOver[]>([])
async function load() {
  try {
    const list = await talks.all()
    all = list.conversations
    allMore = list.more
    left = list.left ?? []
    // What was deleted elsewhere takes what this browser kept of it with it. The list doesn't
    // have the oldest ones, so each that isn't in it is asked for.
    const there = new Set(list.conversations.map(({ ref }) => ref.id))
    for (const id of drafts.kept())
      if (!there.has(id) && (await talks.isGone(id))) drafts.forget(id)
  } catch (error) {
    problem = String(error)
  }
}
void load()

// The search

let text = $state(untrack(() => words))
let found = $state.raw<Found & { text: string }>()
let searches = 0
async function search() {
  const mine = ++searches
  const wanted = text.trim()
  if (!wanted) {
    found = undefined
    return
  }
  try {
    const now = await talks.search(wanted)
    if (mine !== searches) return
    found = { ...now, text: wanted }
    problem = ''
  } catch (error) {
    if (mine === searches) problem = String(error)
  }
}
let timer: ReturnType<typeof setTimeout> | undefined
function typed() {
  clearTimeout(timer)
  timer = setTimeout(() => void search(), 150)
}
onDestroy(() => clearTimeout(timer))
if (untrack(() => text)) void search()

// Removing

let asked = $state.raw<{ id: string; how: How; title: string; removal?: Removal }>()
const loses = $derived(asked?.removal?.loses)
const copy = $derived(loses?.copy)
/**
 * Whether every file of another working copy goes with the copy: those inside of what is removed.
 * Claude Code makes its own in `repo.git/`. Those that aren't named can be anywhere.
 */
const allGo = (lost: { worktrees: string[]; more_worktrees: number }) =>
  lost.more_worktrees === 0 && lost.worktrees.every((name) => /^(worktree|repo\.git)\//.test(name))
let busy = $state(false)
let foot = $state<HTMLElement>()
const placeOf = (element: HTMLElement | undefined) => {
  const { left, top, right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
}
const buttons = new Steady(
  () => placeOf(foot),
  () => false,
)

async function lose(id: string, how: How, title: string) {
  asked = { id, how, title }
  notice = ''
  problem = ''
  await tick()
  dialog?.querySelector<HTMLElement>('h2')?.focus()
  const outcome = await talks.remove(id, how)
  if (asked?.id !== id || asked.how !== how) return
  if (outcome.result === 'done') took(outcome.value)
  else back(outcome.result === 'refused' ? outcome.reason : (outcome.reason ?? unknown))
}
const unknown = 'Flab didn’t answer. Look at the list before you try again.'

function back(why = '') {
  asked = undefined
  problem = why
  void load()
  void search()
}

/** What an answer says: what would be lost, or that it is done. */
function took(removal: Removal) {
  if (!asked) return
  if (removal.loses) {
    asked = { ...asked, title: removal.loses.title, removal }
    buttons.touch()
    return
  }
  const { id, how } = asked
  if (how === 'delete') {
    drafts.forget(id)
    if (shown === id) onShow(null)
  }
  notice = said(how, removal)
  asked = undefined
  void load()
  void search()
  if (removal.done) waits++
  else void askAgain(id, how)
}

function said(how: How, removal: Removal) {
  let words: string
  if (how === 'delete') {
    words = removal.done ? 'The conversation is deleted.' : 'Flab is deleting the conversation.'
    if (removal.engine_kept)
      words += ` The engine still has a copy of it: ${visibly(removal.engine_kept)}.`
    else if (removal.engine_unknown) words += ' Flab doesn’t know if the engine kept a copy of it.'
  } else {
    words = removal.done
      ? 'The private copy is removed. What was changed in it is kept as a patch.'
      : 'Flab is removing the private copy.'
  }
  if (removal.left?.length) words += ' Not all files could be removed. See below.'
  return words
}

/**
 * What takes longer than a request waits for goes on without it, so this asks until it is done. It
 * ends with this page, or with the next thing that is removed.
 */
let waits = 0
onDestroy(() => waits++)
async function askAgain(id: string, how: How) {
  const mine = ++waits
  const became = await becameOf(talks, id, how, () => mine !== waits)
  if (mine !== waits) return
  if (!became || ('going_on' in became && became.going_on))
    notice += ' That takes long. Open this list again later to see if it is done.'
  else if ('refused' in became) {
    notice = ''
    problem = became.refused
  }
  // With `loses`, nothing was decided, so there is nothing to wait for.
  else notice = became.done ? said(how, became) : ''
  void load()
  void search()
}

async function confirm(event: MouseEvent) {
  const sure = asked?.removal?.sure
  if (!asked || !sure || busy || !buttons.allows(event)) return
  busy = true
  const outcome = await talks.remove(asked.id, asked.how, sure)
  busy = false
  if (outcome.result === 'done') took(outcome.value)
  else back(outcome.result === 'refused' ? outcome.reason : (outcome.reason ?? unknown))
}

$effect(() => {
  const first = untrack(() => ask)
  if (first) untrack(() => void lose(first.id, first.how, ''))
})

// Words

const count = (number: number, one: string, many = `${one}s`) =>
  `${number} ${number === 1 ? one : many}`
const states = { asking: 'asks you', working: 'works', ready: 'your turn', interrupted: 'interrupted' }
const stateOf = (one: ConversationSummary) => {
  if (one.closing === 'delete') return 'being deleted'
  return one.state ? states[one.state] : 'can’t be read'
}
const about = (one: ConversationSummary) =>
  [
    one.product && visibly(one.product),
    stateOf(one),
    one.makes && 'makes a tool',
    one.closing === 'remove_copy' && 'copy removed',
    one.changed && when(one.changed),
    one.size !== undefined && sizeOf(one.size),
  ]
    .filter(Boolean)
    .join(' · ')
/** One line, in which nothing can look like anything else. */
const quoted = (piece: string) => visibly(piece.replace(/\s+/g, ' '))

function show(ref: Ref, at?: number) {
  onShow(at === undefined ? ref : { ...ref, at })
  dialog?.close()
}
</script>

<!-- By their places, because two names that aren't UTF-8 can look the same. -->
{#snippet names(all: string[], more = 0)}
  <ul class="files">
    {#each all as name, at (at)}<li><bdi>{exactly(name)}</bdi></li>{/each}
    {#if more > 0}<li class="quiet">and {more} more</li>{/if}
  </ul>
{/snippet}

{#snippet row(one: ConversationSummary)}
  <div class="head">
    <button class="title" onclick={() => show(one.ref)}>
      <bdi>{exactly(one.title) || untitled}</bdi>
    </button>
    <span class="small quiet">{about(one)}</span>
  </div>
{/snippet}

{#snippet acts(one: ConversationSummary)}
  <span class="acts">
    {#if one.copy}
      <button
        class="small"
        aria-label="Remove the copy of “{visibly(one.title) || untitled}”"
        onclick={() => void lose(one.ref.id, 'remove-copy', one.title)}
      >
        Remove the copy…
      </button>
    {/if}
    <button
      class="small"
      aria-label="Delete “{visibly(one.title) || untitled}”"
      onclick={() => void lose(one.ref.id, 'delete', one.title)}
    >
      Delete…
    </button>
  </span>
{/snippet}

<dialog
  bind:this={dialog}
  {@attach (element) => {
    const back = modal(element)
    element.querySelector<HTMLElement>('input')?.focus()
    return back
  }}
  aria-labelledby="finder-heading"
  onclose={onClose}
>
  {#if asked}
    <div class="body">
      <h2 id="finder-heading" class="panel-title" tabindex="-1">
        {asked.how === 'delete' ? 'Delete this conversation?' : 'Remove the private copy?'}
      </h2>
      {#if asked.title}<p class="quoted"><bdi>{exactly(asked.title)}</bdi></p>{/if}
      {#if asked.removal?.changed}
        <p class="attention" role="alert">
          Something changed since you looked, so nothing was done. This is how it is now.
        </p>
      {/if}
      {#if !loses}
        <p class="quiet" role="status">Flab looks at what would be lost…</p>
      {:else}
        {#if asked.how === 'delete'}
          <p>
            Gone for good: {count(loses.messages, 'message')} of yours,
            {count(loses.answers, 'answer')} and everything else in it, {sizeOf(loses.size)} in all.
          </p>
        {:else}
          <p>
            The copy and its repository go, {sizeOf(loses.size)}. You can still read the
            conversation, but not go on with it.
          </p>
        {/if}
        {#if loses.own_files?.length}
          <p><strong>Files in its folder</strong> <span class="small quiet">lost</span></p>
          {@render names(loses.own_files, loses.more_own_files)}
        {/if}
        {#if loses.others?.length}
          <p>
            <strong>Also in its folder</strong>
            <span class="small quiet">lost. Flab didn’t put these there</span>
          </p>
          {@render names(loses.others, loses.more_others)}
        {/if}
        {#if loses.own_unsure}
          <p class="attention">
            Flab can’t say what else is in its folder: {visibly(loses.own_unsure)}
          </p>
        {/if}
        {#if copy}
          {#if copy.problem}
            <p class="attention">
              Flab can’t read what is in the private copy: {visibly(copy.problem)}
            </p>
          {:else if copy.files.length === 0}
            {#if !copy.unsure}<p>The files in the private copy are as they were.</p>{/if}
          {:else}
            <p>
              <strong>Changed in the private copy</strong>
              <span class="small quiet">
                {asked.how === 'delete' ? 'lost, unless a branch has it' : 'kept as a patch'}
              </span>
            </p>
            <ul class="files">
              {#each copy.files as file, at (at)}
                <li>
                  <bdi>{exactly(file.path)}</bdi>
                  <span class="small quiet">{file.change}</span>
                  {#if file.private}
                    <span class="small quiet">
                      · usually holds a secret{asked.how === 'delete' ? '' : ', and the patch has it'}
                    </span>
                  {/if}
                </li>
              {/each}
              {#if copy.more_files > 0}
                <li class="quiet">and {copy.more_files} more</li>
              {/if}
            </ul>
          {/if}
          {#if copy.ignored.length > 0}
            <p>
              <strong>Lost</strong>
              <span class="small quiet">Git ignores these, so the patch doesn’t have them</span>
            </p>
            {@render names(copy.ignored, copy.more_ignored)}
          {/if}
          {#if copy.repositories.length > 0}
            <p>
              <strong>Repositories inside</strong>
              <span class="small quiet">Flab can’t see what is changed in there, and it is lost</span>
            </p>
            {@render names(copy.repositories, copy.more_repositories)}
          {/if}
          {#if copy.staged.length > 0}
            <p>
              <strong>Staged, and not like that in the file</strong>
              <span class="small quiet">lost. The patch has the files as they are</span>
            </p>
            {@render names(copy.staged, copy.more_staged)}
          {/if}
          {#if copy.worktrees.length > 0}
            <p>
              <strong>Not committed in other working copies</strong>
              <span class="small quiet">
                {asked.how === 'delete' || allGo(copy)
                  ? 'lost. No patch has them'
                  : 'No patch has them. What is under worktree/ or repo.git/ is lost. Other files stay, and Git can’t use their folder any more'}
              </span>
            </p>
            {@render names(copy.worktrees, copy.more_worktrees)}
          {/if}
          {#if copy.commits.length > 0}
            <p>
              <strong>{count(copy.commits.length + copy.more_commits, 'commit')} made in the copy</strong>
              <span class="small quiet">lost. A patch of the files doesn’t hold commits</span>
            </p>
            {@render names(copy.commits, copy.more_commits)}
          {/if}
          {#if copy.tags.length > 0}
            <p>
              <strong>{count(copy.tags.length + copy.more_tags, 'tag')} made in the copy</strong>
              <span class="small quiet">lost, with what is written in them</span>
            </p>
            {@render names(copy.tags, copy.more_tags)}
          {/if}
          {#if copy.stashes.length > 0}
            <p>
              <strong>
                {count(copy.stashes.length + copy.more_stashes, 'stash entry', 'stash entries')}
              </strong>
              <span class="small quiet">lost. The patch doesn’t hold them</span>
            </p>
            {@render names(copy.stashes, copy.more_stashes)}
          {/if}
          {#if copy.unsure}
            <p class="attention">Flab can’t say what else is lost: {visibly(copy.unsure)}</p>
          {/if}
        {/if}
        {#if asked.how === 'delete'}
          {#if loses.work + loses.runs + loses.branches.length > 0}
            <p>
              <strong>Stays</strong>: {[
                loses.work && count(loses.work, 'work item'),
                loses.runs && count(loses.runs, 'run'),
                loses.branches.length &&
                  `${loses.branches.length === 1 ? 'the branch' : 'the branches'} ${loses.branches.map(exactly).join(', ')}`,
              ]
                .filter(Boolean)
                .join(', ')}.
            </p>
          {/if}
          <p class="small quiet">
            Flab also asks the engine to delete its own copy. What a model’s provider got is not in
            Flab’s hands.
          </p>
        {/if}
      {/if}
    </div>
    <div class="foot">
      <div class="end" bind:this={foot}>
        <button class="main" onclick={() => back()}>Keep it</button>
        <button aria-disabled={busy || !loses || !buttons.ready} onclick={confirm}>
          {asked.how === 'delete' ? 'Delete for good' : 'Remove the copy'}
        </button>
      </div>
    </div>
  {:else}
    <div class="body">
      <h2 id="finder-heading" class="panel-title" tabindex="-1">All conversations</h2>
      <input
        type="search"
        aria-label="Words to find"
        placeholder="Find words in titles and texts"
        autocomplete="off"
        bind:value={text}
        oninput={typed}
      />
      {#if notice}<p class="notice" role="status">{notice}</p>{/if}
      {#if problem}<p class="attention" role="alert">{visibly(problem)}</p>{/if}
      {#if left.length > 0}
        <section class="attention" aria-label="What couldn’t be removed">
          <p><strong>Not all of it could be removed.</strong> Flab tries again at each look.</p>
          {#each left as one (one.id)}
            <p class="small"><bdi>{exactly(one.folder)}</bdi></p>
            <ul class="files small">
              {#each one.left as stays, at (at)}
                <li><bdi>{exactly(stays.path)}</bdi>: {visibly(stays.why)}</li>
              {/each}
            </ul>
          {/each}
        </section>
      {/if}
      {#if found && text.trim()}
        <p class="small quiet" role="status">
          {#if found.conversations.length === 0}
            Nothing has all of these words.
          {:else}
            {found.more
              ? `The newest ${found.conversations.length} conversations with these words.`
              : `${count(found.conversations.length, 'conversation')} with these words.`}
          {/if}
        </p>
        <ul class="list" aria-label="Found">
          {#each found.conversations as one (one.ref.id)}
            <li>
              {@render row(one)}
              <ul class="hits">
                {#each one.hits.filter((hit) => hit.kind !== 'title') as hit, index (index)}
                  <li>
                    <button class="hit" onclick={() => show(one.ref, hit.entry)}>
                      <span class="small quiet">{whoWrote(hit)}</span>
                      <q>
                        {#each hit.text as piece, at (at)}
                          {#if piece.found}<mark>{quoted(piece.text)}</mark>{:else}{quoted(piece.text)}{/if}
                        {/each}
                      </q>
                    </button>
                  </li>
                {/each}
                {#if one.more_hits}<li class="small quiet">and more before these</li>{/if}
              </ul>
              {@render acts(one)}
            </li>
          {/each}
        </ul>
      {:else if all}
        <ul class="list" aria-label="Conversations">
          {#each all as one (one.ref.id)}
            <li>
              {@render row(one)}
              {@render acts(one)}
            </li>
          {:else}
            <li class="quiet">There is none yet. Conversations that you begin are listed here.</li>
          {/each}
        </ul>
        {#if allMore}<p class="small quiet">There are older ones. The search finds them.</p>{/if}
      {:else}
        <p class="quiet">Loading…</p>
      {/if}
    </div>
    <div class="foot">
      <div class="end">
        <button onclick={() => dialog?.close()}>Close</button>
      </div>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(720px, 100vw - 16px);
    max-height: calc(100dvh - 16px);
    padding: 0;
    overflow: hidden;
  }

  /* The buttons stay where they are, however long the rest is. */
  dialog[open] {
    display: flex;
    flex-direction: column;
    height: calc(100dvh - 16px);
  }

  .body {
    display: grid;
    grid-auto-rows: max-content;
    flex: 1;
    align-content: start;
    gap: 10px;
    min-height: 0;
    padding: 16px 20px;
    overflow-x: hidden;
    overflow-y: auto;
    overflow-wrap: anywhere;
  }

  .foot {
    flex: none;
    padding: 10px 20px 14px;
    border-top: 1px solid var(--flab-line);
  }

  .end {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  h2 {
    outline: none;
  }

  input {
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .list > li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 4px 12px;
    padding: 8px 0;
    border-bottom: 1px solid var(--flab-line);
  }

  .head {
    display: grid;
    justify-items: start;
    min-width: 0;
  }

  .title,
  .hit {
    min-width: 0;
    max-width: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: start;
    overflow-wrap: anywhere;
  }

  /* Without a radius of its own, the ring around a long title would be cut into its words. */
  .title {
    min-height: 32px;
    border-radius: var(--flab-shape-item);
    font-weight: 600;
  }

  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }

  .hits {
    display: grid;
    grid-column: 1 / -1;
    grid-row: 2;
    gap: 2px;
  }

  .hit {
    display: grid;
    grid-template-columns: 9em minmax(0, 1fr);
    align-items: baseline;
    gap: 8px;
    width: 100%;
    min-height: 44px;
    padding: 4px 8px;
    border-radius: var(--flab-shape-item);
  }

  .hit:hover {
    background: var(--flab-quiet);
  }

  .quoted {
    padding: 8px 12px;
    border-inline-start: 3px solid var(--flab-line);
    font-weight: 600;
  }

  mark {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .files {
    display: grid;
    gap: 2px;
    padding-left: 18px;
    list-style: disc;
  }

  .attention {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .notice {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-quiet);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (max-width: 560px) {
    .list > li {
      grid-template-columns: minmax(0, 1fr);
    }

    .hits {
      grid-row: auto;
    }

    .hit {
      grid-template-columns: minmax(0, 1fr);
      gap: 0;
    }

    .acts {
      justify-content: flex-start;
    }
  }
</style>
