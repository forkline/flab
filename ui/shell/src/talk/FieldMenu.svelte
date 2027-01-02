<script lang="ts">
/**
 * The menu at the word that somebody writes in the field: what the engine's commands do at `/`, and at
 * `@` the files of the folder and then the conversations. The keyboard stays in the field.
 */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import { canBeWritten, commandsFor, conversationsFor, wordAt, writtenPath } from './at-caret.ts'
import type { FilesIn, FoundFiles } from './source.ts'

interface Props {
  id: string
  api: FlabApi
  field: HTMLTextAreaElement | undefined
  /** What is in the field. */
  text: string
  /** How the engine is called. */
  engine: string
  /** Without the `/`. Missing until the engine has said them. */
  commands: string[] | undefined
  descriptions: Record<string, string> | undefined
  /** Whose files. Nothing if there is no folder with any. */
  folder: FilesIn | undefined
  find(folder: FilesIn, text: string): Promise<FoundFiles>
  /** The one that is open, which can't go along with itself. */
  own: string | undefined
  /** A question has the room, or nothing can be added now. */
  isOff: boolean
  onConversation(conversation: Ref): void
}

const {
  id,
  api,
  field,
  text,
  engine,
  commands,
  descriptions = {},
  folder,
  find,
  own,
  isOff,
  onConversation,
}: Props = $props()

type Item =
  | { kind: 'command'; key: string; name: string; what: string }
  | { kind: 'file'; key: string; path: string }
  | { kind: 'conversation'; key: string; ref: Ref; title: string }

let caret = $state(0)
/** It opens when somebody writes, and not when they only go through what they wrote. */
let isTyped = $state(false)
/** Where the word begins that it was closed at. */
let shut = $state<number>()
/** The one that the arrows went to. Without one, it is the first. */
let moved = $state<string>()
let panel = $state<HTMLElement>()

const word = $derived.by(() => {
  const at = isTyped && !isOff ? wordAt(text, caret) : undefined
  return at?.start === shut ? undefined : at
})
const isAt = $derived(word?.sign === '@')

// Files

/** More than that, and the conversations below them are far away. */
const mostFiles = 20
/** Nobody looks for a file with more letters than that. */
const longest = 200
const place = $derived(folder && JSON.stringify(folder))
let found = $state.raw<FoundFiles & { place: string; letters: string; problem?: string }>()
const wanted = $derived.by(() => {
  const letters = word?.letters ?? ''
  return isAt && folder && place && letters.length <= longest ? { folder, place, letters } : undefined
})
const isLate = $derived(
  wanted !== undefined && (found?.place !== wanted.place || found.letters !== wanted.letters),
)
let isLooking = false
/** One request at a time, however fast somebody writes, and then only for the latest letters. */
async function look() {
  if (isLooking) return
  isLooking = true
  try {
    while (wanted && isLate) {
      const { folder, place, letters } = wanted
      found = await find(folder, letters).then(
        (now) => ({ ...now, place, letters }),
        (error) => ({
          files: [],
          more: false,
          place,
          letters,
          problem: error instanceof Error ? error.message : String(error),
        }),
      )
    }
  } finally {
    isLooking = false
  }
}
$effect(() => {
  if (isLate) untrack(() => void look())
})
$effect(() => {
  // The next time the folder can hold others.
  if (!isAt) found = undefined
})
/** Until the new ones are there, those of the letters before that fit still. */
const files = $derived.by(() => {
  if (!wanted || found?.place !== wanted.place) return []
  const letters = wanted.letters.toLowerCase()
  return found.files.filter(
    (path) => canBeWritten(path) && (!isLate || path.toLowerCase().includes(letters)),
  )
})

// Conversations

let others = $state.raw<Watched<unknown[]>>()
$effect(() => {
  if (!isAt) return
  const list = untrack(() => watched(api, (reader) => reader.list('flab/conversation', null)))
  others = list
  return () => {
    others = undefined
    list.close()
  }
})

const items = $derived.by((): Item[] => {
  if (!word) return []
  const { letters } = word
  if (word.sign === '/')
    return commandsFor(commands ?? [], letters).map((name) => ({
      kind: 'command',
      key: `/${name}`,
      name,
      what: (Object.hasOwn(descriptions, name) && descriptions[name]?.trim()) || '',
    }))
  // They would move down when the files come, under somebody’s finger.
  if (isLate && found === undefined) return []
  const all = (others?.value ?? []) as ConversationSummary[]
  return [
    ...files.slice(0, mostFiles).map((path): Item => ({ kind: 'file', key: `@${path}`, path })),
    ...conversationsFor(all, own, letters).map(
      ({ ref, title }): Item => ({ kind: 'conversation', key: `# ${ref.id}`, ref, title }),
    ),
  ]
})
const at = $derived(Math.max(0, items.findIndex(({ key }) => key === moved)))

/** What else there is to know, below the list. */
const note = $derived.by(() => {
  if (!word) return ''
  if (word.sign === '@') {
    if (found?.problem) return `Flab can’t look at the files: ${visibly(found.problem)}`
    return (found?.more && files.length > 0) || files.length > mostFiles ? 'More files fit. Write more letters.' : ''
  }
  if (!commands) return `${visibly(engine)} says its commands once the conversation has begun.`
  return word.isFirst || items.length === 0
    ? ''
    : 'A command runs at the beginning of a message. Here it is a word for the agent.'
})
const isShown = $derived(items.length > 0 || note !== '' || (isAt && isLate))

// The keyboard

/** After each change that somebody makes in the field. */
export function typed(event: Event) {
  if (!field) return
  const how = event instanceof InputEvent ? event.inputType : ''
  caret = field.selectionEnd
  isTyped = /^(insert(Text|CompositionText|ReplacementText)|delete)/.test(how)
  moved = undefined
  if (wordAt(field.value, caret)?.start !== shut) shut = undefined
}

function select() {
  if (!field || document.activeElement !== field || !isTyped) return
  const now = wordAt(field.value, field.selectionEnd)
  if (field.selectionStart !== field.selectionEnd || now?.start !== word?.start) isTyped = false
  else caret = field.selectionEnd
}

/** Whether the key was for the menu, and so for nothing else. */
export function press(event: KeyboardEvent) {
  if (!isShown || !word || event.isComposing) return false
  if (event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return false
  const { key } = event
  if (key === 'Escape') shut = word.start
  else if ((key === 'ArrowDown' || key === 'ArrowUp') && items.length > 0) {
    moved = items.at((at + (key === 'ArrowDown' ? 1 : -1)) % items.length)?.key
    void tick().then(() => panel?.querySelector('.at')?.scrollIntoView({ block: 'nearest' }))
  } else if (key === 'Enter' || key === 'Tab') {
    const item = items[at]
    // Before the files are there, nobody can mean to send the letters that look for one.
    if (!item && !(key === 'Enter' && isLate)) return false
    if (item && !event.repeat) choose(item)
  } else return false
  event.preventDefault()
  event.stopPropagation()
  return true
}

function choose(item: Item) {
  if (!field || !word) return
  const { start, end } = word
  const written =
    item.kind === 'command' ? `/${item.name}` : item.kind === 'file' ? writtenPath(item.path) : ''
  const hasSpace = /^\s/.test(text.slice(end))
  field.focus({ preventScroll: true })
  field.setSelectionRange(start, end)
  // So that the browser can take it back with the keys for that.
  const isDone = written
    ? document.execCommand('insertText', false, hasSpace ? written : `${written} `)
    : document.execCommand('delete')
  if (!isDone) {
    field.setRangeText(written && !hasSpace ? `${written} ` : written, start, end, 'end')
    field.dispatchEvent(new Event('input', { bubbles: true }))
  }
  if (written && hasSpace) field.setSelectionRange(field.selectionEnd + 1, field.selectionEnd + 1)
  isTyped = false
  if (item.kind === 'conversation') onConversation(item.ref)
}

// For a screen reader, which stays in the field.
$effect(() => {
  if (!field) return
  const now = isShown && items.length > 0
  field.setAttribute('aria-autocomplete', 'list')
  for (const [name, value] of [
    ['aria-controls', now && id],
    ['aria-activedescendant', now && `${id}-${at}`],
  ] as const)
    if (value) field.setAttribute(name, value)
    else field.removeAttribute(name)
})

// Its place

/** On the edge of the field, above it, or below it where there is more room. */
function put() {
  const box = field?.closest('[data-field]')?.getBoundingClientRect()
  if (!panel || !box) return
  const above = box.top - 8
  const below = innerHeight - box.bottom - 8
  const isBelow = above < Math.min(220, below)
  panel.classList.toggle('below', isBelow)
  panel.style.left = `${box.left + 12}px`
  panel.style.width = `${box.width - 24}px`
  panel.style.maxHeight = `${Math.max(0, Math.min(330, isBelow ? below : above))}px`
  panel.style.top = isBelow ? `${box.bottom - 1}px` : 'auto'
  panel.style.bottom = isBelow ? 'auto' : `${innerHeight - box.top - 1}px`
}
$effect(() => {
  if (!panel || !field) return
  panel.showPopover()
  put()
  // A press on it, also beside its lines, leaves the keyboard in the field.
  panel.addEventListener('mousedown', (event) => event.preventDefault())
  const moves = new ResizeObserver(put)
  const box = field.closest('[data-field]')
  if (box) moves.observe(box)
  return () => moves.disconnect()
})
$effect(() => {
  const leaves = () => {
    isTyped = false
  }
  field?.addEventListener('blur', leaves)
  return () => field?.removeEventListener('blur', leaves)
})

const PICTURES = {
  file: 'M7 3h7l4 4v14H7zM14 3v4h4',
  conversation: 'M4 5h16v11H10l-4 4v-4H4z',
}
const nameIn = (path: string) => path.slice(path.lastIndexOf('/') + 1)
const folderOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf('/')))
</script>

<svelte:document onselectionchange={select} />
<svelte:window
  onresize={put}
  onscrollcapture={(event) => !panel?.contains(event.target as Node) && put()}
/>

{#if isShown}
  <div
    bind:this={panel}
    popover="manual"
    class={['menu', items.length === 0 && !note && 'late']}
  >
    {#if items.length > 0}
      <!-- The keyboard stays in the field, which names the one that Enter would take. -->
      <div {id} role="listbox" aria-label={isAt ? 'Files and conversations' : `Commands of ${visibly(engine)}`}>
        {#each items as item, index (item.key)}
          <div
            id="{id}-{index}"
            role="option"
            tabindex="-1"
            aria-selected={index === at}
            class={['option', index === at && 'at']}
            onpointermove={() => (moved = item.key)}
            onclick={() => choose(item)}
            onkeydown={undefined}
          >
            {#if item.kind === 'command'}
              <code>/{visibly(item.name)}</code>
              <span class="more">{visibly(item.what)}</span>
            {:else if item.kind === 'file'}
              <Icon path={PICTURES.file} size={15} />
              <span class="name">{nameIn(item.path)}</span>
              <span class="more">{folderOf(item.path)}</span>
            {:else}
              <Icon path={PICTURES.conversation} size={15} />
              <span class="name">{visibly(item.title)}</span>
              <span class="kind">Conversation</span>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
    {#if note || items.length === 0}
      <p class="small quiet">{note || 'Looks for files…'}</p>
    {/if}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 4px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: 12px 12px 0 0;
    background: var(--flab-panel);
    box-shadow: 0 -8px 28px rgb(0 0 0 / 0.12);
    color: var(--flab-text);
    font-size: 13.5px;
  }

  .menu:global(.below) {
    border-radius: 0 0 12px 12px;
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.12);
  }

  /* Mostly the files are there before anybody could read that Flab looks for them. */
  .late {
    animation: come 0s 250ms both;
  }

  @keyframes come {
    from {
      visibility: hidden;
    }
  }

  .option {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    padding: 4px 9px;
    border-radius: 8px;
    cursor: pointer;
  }

  .option.at {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  code {
    flex: none;
    max-width: 60%;
    font-size: 13px;
  }

  .name,
  .more,
  code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    flex: 0 1 auto;
    min-width: 0;
  }

  .more {
    flex: 1 1 0;
    min-width: 0;
  }

  .more,
  .kind,
  .quiet {
    color: var(--flab-text-quiet);
  }

  .more,
  .kind {
    font-size: 12.5px;
  }

  .kind {
    flex: none;
    margin-left: auto;
  }

  /* More of what the one does that Enter would take. */
  .at code + .more {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    white-space: normal;
  }

  p {
    padding: 5px 9px;
  }

  @media (pointer: coarse), (width < 760px) {
    .option {
      min-height: 44px;
    }
  }
</style>
