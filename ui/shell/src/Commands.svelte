<script lang="ts">
/**
 * Commands, and below them the conversations that have the words. The conversations come a moment
 * later than the commands, so nothing that they bring moves a command or changes what Enter does.
 * It is Flab's own dialog: no tool learns what somebody types here, or what is found. See
 * `docs/decisions/0088-finding-and-deleting.md`.
 */
import type { Ref } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import { type Command, findCommands } from './commands.ts'
import { modal } from './hands.ts'
import { shortcut } from './keys.ts'
import { when } from './shared.ts'
import Quote from './talk/Quote.svelte'
import type { Found, FoundIn } from './talk/source.ts'
import { Steady } from './talk/steady.svelte.ts'
import { whoWrote } from './talk/words.ts'
import { exactly, untitled, visibly } from './visibly.ts'

interface Props {
  commands: Command[]
  /** Finds conversations, the newest first. */
  search(words: string): Promise<Found>
  onRun(): void
  onShow(conversation: Ref): void
  /** To the list of all conversations, with these words in its search. */
  onFind(words: string): void
  onClose(): void
}

const { commands, search, onRun, onShow, onFind, onClose }: Props = $props()

/** Together with their heading and a command, these fit into the list. */
const most = 5
/** After this long without an answer, the palette says so. One that comes later is still shown. */
const longest = 10_000

type Row = { key: string } & (
  | { is: 'command'; command: Command }
  | { is: 'talk'; talk: FoundIn }
  | { is: 'finder' }
)

let dialog = $state<HTMLDialogElement>()
let list = $state<HTMLElement>()
let group = $state<HTMLElement>()
let query = $state('')

// The commands

const matching = $derived.by(() => {
  const seen = new Map<string, number>()
  return findCommands(commands, query).map((command): Row => {
    const name = JSON.stringify([command.group, command.label])
    const number = (seen.get(name) ?? 0) + 1
    seen.set(name, number)
    return { key: `command ${name} ${number}`, is: 'command', command }
  })
})

// The conversations

/** What the conversations are looked for with. */
let words = $state('')
let found = $state.raw<Found>()
let problem = $state('')
let isLate = $state(false)
/** The commands that stood there when the conversations came. */
let stood = $state.raw<Set<string>>()
let timer: ReturnType<typeof setTimeout> | undefined

function typed() {
  chosenKey = undefined
  if (list) list.scrollTop = 0
  const now = query.trim()
  if (now === words) return
  // What was found for other words says nothing about these.
  words = now
  found = stood = undefined
  problem = ''
  isLate = false
  clearTimeout(timer)
  if (now) timer = setTimeout(() => void look(now), 150)
}
let gone = false
onDestroy(() => {
  gone = true
  clearTimeout(timer)
})

async function look(wanted: string) {
  timer = setTimeout(() => (isLate = true), longest)
  try {
    const now = await search(wanted)
    if (gone || wanted !== words) return
    if (now.conversations.length > 0) stood = new Set(matching.map(({ key }) => key))
    found = now
    steady.touch()
  } catch (error) {
    if (!gone && wanted === words) problem = String(error)
  } finally {
    if (wanted === words) clearTimeout(timer)
  }
}

/** A conversation counts once it has been at its place for a moment. A command always does. */
const steady = new Steady(
  () => {
    const { left, top, width } = dialog?.getBoundingClientRect() ?? new DOMRect()
    // Without how far the list is scrolled: the person does that.
    return [left, top, width, group?.offsetTop ?? 0].map(Math.round).join(' ')
  },
  // A key that somebody holds was pressed for what was there before.
  (event) => event instanceof KeyboardEvent && event.repeat,
)

// All of it

const first = $derived(stood ? matching.filter(({ key }) => stood?.has(key)) : matching)
const talks = $derived<Row[]>([
  ...(found?.conversations ?? [])
    .slice(0, most)
    .map((talk): Row => ({ key: `talk ${talk.ref.id}`, is: 'talk', talk })),
  ...(found && (found.more || found.conversations.length > most)
    ? [{ key: 'finder', is: 'finder' } as const]
    : []),
])
/** A tool can add a command at any moment. Above the conversations it would move them. */
const late = $derived(stood ? matching.filter(({ key }) => !stood?.has(key)) : [])
const rows = $derived([...first, ...talks, ...late])

let chosenKey = $state<string>()
const chosen = $derived(
  Math.max(
    0,
    rows.findIndex(({ key }) => key === chosenKey),
  ),
)

$effect(() => {
  // A command that went away moves what is below it.
  if (rows) untrack(() => steady.look())
})

/** Only what is known: what Flab couldn't read isn't in its search either. */
const says = $derived.by(() => {
  if (!words) return ''
  const none = matching.length === 0 ? 'No command has these words. ' : ''
  if (problem) return `${none}Flab couldn’t look through your conversations: ${visibly(problem)}`
  if (!found && isLate)
    return `${none}Flab doesn’t answer, so no conversation was looked through yet. What it finds still comes here.`
  if (!found) return `${none}Looking through your conversations…`
  const number = found.conversations.length
  if (number === 0)
    return none
      ? 'Flab found no command and no conversation with all of these words. Try fewer.'
      : 'Flab found no conversation with all of these words.'
  if (found.more) return `The newest ${most} of more than ${number} conversations with these words.`
  if (number > most) return `The newest ${most} of ${number} conversations with these words.`
  return number === 1 ? '1 conversation with these words.' : `${number} conversations with these words.`
})

let closed = false

/** The dialog's own event comes a moment later, too late for someone who opens it again. */
function close() {
  if (closed) return
  closed = true
  dialog?.close()
  onClose()
}

/** The newest place with the words. If the title has them, the conversation opens where it is. */
const placeIn = ({ hits }: FoundIn) =>
  hits.some(({ kind }) => kind === 'title') ? undefined : hits.at(-1)

function press(row: Row | undefined, event: Event) {
  if (!row || (row.is !== 'command' && !steady.allows(event))) return
  // Closing first gives the keyboard back, and the command may then move it.
  close()
  onRun()
  if (row.is === 'command') row.command.run()
  else if (row.is === 'finder') onFind(words)
  else {
    const at = placeIn(row.talk)?.entry
    onShow(at === undefined ? row.talk.ref : { ...row.talk.ref, at })
  }
}

function onkeydown(event: KeyboardEvent) {
  // Enter also ends a word in a script that is written with help.
  if (event.isComposing) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step && rows.length) {
    const next = (chosen + step + rows.length) % rows.length
    chosenKey = rows[next]?.key
    document.getElementById(`command-${next}`)?.scrollIntoView({ block: 'nearest' })
  } else if (event.key === 'Enter') {
    press(rows[chosen], event)
  } else {
    return
  }
  event.preventDefault()
}
</script>

<svelte:window onresize={() => steady.look()} />

{#snippet option(row: Row, index: number)}
  <!-- svelte-ignore a11y_click_events_have_key_events: the text field handles the keys -->
  <!-- biome-ignore lint/a11y/useKeyWithClickEvents: the text field handles the keys -->
  <div
    id="command-{index}"
    role="option"
    tabindex="-1"
    class={{ talk: row.is === 'talk' }}
    aria-selected={index === chosen}
    aria-keyshortcuts={row.is === 'command' && row.command.keys ? shortcut(row.command.keys) : undefined}
    aria-disabled={row.is !== 'command' && !steady.ready}
    onclick={(event) => press(row, event)}
  >
    {#if row.is === 'command'}
      <span>{row.command.label}</span>
      {#if row.command.waiting}
        <span class="waiting">
          {row.command.waiting}<span class="words">{' '}{row.command.waiting === 1 ? 'needs' : 'need'} you</span>
        </span>
      {/if}
      {#if row.command.keys}<kbd class="quiet" aria-hidden="true">{row.command.keys}</kbd>{/if}
      <small class="quiet">{row.command.group}</small>
    {:else if row.is === 'finder'}
      <span>More conversations with these words…</span>
    {:else}
      {const { title, product, changed } = $derived(row.talk)}
      {const place = $derived(placeIn(row.talk))}
      <span class="title" dir="auto">{exactly(title) || untitled}</span>
      <small class="quiet">
        {#if product}<bdi>{visibly(product)}</bdi>{/if}
        {#if product && changed}·{/if}
        {#if changed}{when(changed)}{/if}
      </small>
      {#if place}
        <small class="place">
          <span class="who quiet">{whoWrote(place)}</span>
          {#key place.text}<Quote text={place.text} />{/key}
        </small>
      {/if}
    {/if}
  </div>
{/snippet}

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-label="Commands"
  closedby="any"
  onclose={close}
>
  <!-- svelte-ignore a11y_autofocus: a palette is for typing right away -->
  <input
    type="text"
    role="combobox"
    aria-label="Find a command or a conversation"
    aria-expanded="true"
    aria-controls="commands"
    aria-activedescendant={rows.length ? `command-${chosen}` : undefined}
    placeholder="Command or conversation"
    autocomplete="off"
    spellcheck="false"
    autofocus
    bind:value={query}
    oninput={typed}
    {onkeydown}
  >
  <!-- A press that doesn't count yet leaves the keyboard in the field. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={list}
    id="commands"
    role="listbox"
    tabindex="-1"
    aria-label="Commands and conversations"
    onmousedown={(event) => event.preventDefault()}
  >
    {#each first as row, index (row.key)}{@render option(row, index)}{/each}
    {#if talks.length > 0}
      <!-- biome-ignore lint/a11y/useSemanticElements: a listbox has no fieldset in it -->
      <div bind:this={group} role="group" aria-labelledby="commands-talks">
        <div id="commands-talks" class="heading quiet">Conversations</div>
        {#each talks as row, index (row.key)}{@render option(row, first.length + index)}{/each}
      </div>
    {/if}
    {#if late.length > 0}
      <!-- Without a heading, they would look like conversations. -->
      <!-- biome-ignore lint/a11y/useSemanticElements: a listbox has no fieldset in it -->
      <div role="group" aria-labelledby="commands-late">
        <div id="commands-late" class="heading quiet">More commands</div>
        {#each late as row, index (row.key)}
          {@render option(row, first.length + talks.length + index)}
        {/each}
      </div>
    {/if}
  </div>
  <p class="quiet" role="status">{says}</p>
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 24px);
    margin-top: min(14vh, 120px);
    padding: 8px;
  }

  input {
    width: 100%;
    height: 48px;
    padding: 0 12px;
    border: 0;
    border-bottom: 1px solid var(--flab-line);
    background: none;
    color: inherit;
    font: inherit;
    font-size: 16px;
  }

  input::placeholder {
    color: var(--flab-text-quiet);
    opacity: 1;
  }

  /* The chosen row shows where the keyboard is. */
  input:focus-visible {
    border-bottom: 2px solid var(--flab-selected-text);
    outline: none;
  }

  [role='listbox'] {
    /* Whole rows, so that it doesn’t end in the middle of one. */
    max-height: round(down, min(420px, 60vh), 44px);
    margin-top: 8px;
    overflow-y: auto;
    /* The chosen one isn't left where the list fades. */
    scroll-padding-bottom: 32px;
  }

  /* The last row fades while there is more below. A list that doesn't scroll stays as it is. */
  @supports (animation-timeline: scroll()) {
    [role='listbox'] {
      animation: more 1ms linear;
      animation-timeline: scroll(self);
      animation-range: calc(100% - 2px) 100%;
      animation-fill-mode: both;
    }
  }

  @keyframes more {
    from {
      mask-image: linear-gradient(#000 calc(100% - 40px), transparent);
    }

    to {
      mask-image: linear-gradient(#000 100%, #000);
    }
  }

  kbd {
    margin-left: auto;
    font: var(--flab-type-size-code) var(--flab-type-code);
    white-space: nowrap;
  }

  [role='option'] {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--flab-shape-item);
    cursor: default;
  }

  /* As in the navigation, beside the name. */
  .waiting {
    min-width: 22px;
    margin-right: auto;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12.5px;
    font-weight: 700;
    line-height: 20px;
    text-align: center;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .heading {
    padding: 10px 12px 2px;
    font-size: var(--flab-type-size-small);
  }

  /* The title and when it changed, and below them the place with the words. */
  .talk {
    flex-wrap: wrap;
    gap: 0 12px;
    align-content: center;
    padding-block: 5px;
  }

  /* All of a long one, also for those with a keyboard or a finger. */
  .title {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* An agent can have a long name, and what it wrote still has room. */
  .place {
    display: flex;
    flex: 0 0 100%;
    gap: 0.4em;
    min-width: 0;
  }

  .who {
    flex: none;
    max-width: 50%;
  }

  @media (max-width: 480px) {
    .title {
      flex: 0 0 100%;
    }
  }

  [role='option']:hover {
    background: var(--flab-quiet);
  }

  [aria-selected='true'],
  [aria-selected='true']:hover {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  /* It counts in a moment, also the chosen one. */
  [role='option'][aria-disabled='true'] {
    color: var(--flab-text-quiet);
  }

  p {
    padding: 8px 12px 6px;
    font-size: var(--flab-type-size-small);
  }

  p:empty {
    padding: 0;
  }
</style>
