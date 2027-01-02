<script lang="ts">
/**
 * The mode, beside the engine and the model: how much the engine asks, in Flab's words, and on a
 * press what each mode does. See
 * `docs/decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own`.
 */
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import {
  doesIn,
  type OwnMode,
  plainly,
  saysHowMuch,
  shortly,
  sureness,
  unsaid,
  wordsOf,
} from './mode.ts'
import Popped from './Popped.svelte'
import type { Mode, ShownMode } from './source.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** The name of the engine. */
  engine: string
  /** A conversation that is there. */
  isThere: boolean
  /** What the engine offers, and the one that it said for this conversation. */
  modes: Mode[]
  mode: Mode | undefined
  /** Before that: the one in which it will begin, as far as Flab knows it. */
  shownMode: ShownMode | undefined
  /** Where that one comes from. */
  own: OwnMode | undefined
  /** The one that a person chose and the engine doesn’t use yet. */
  chosen: string | undefined
  /** A message waits, and another mode alone doesn’t send it. */
  isHeld: boolean
  /** A message goes as soon as the engine has started, also in a mode that was chosen by mistake. */
  isStarting: boolean
  /** A message is on its way to Flab, with the mode that the field said. */
  isSending: boolean
  /** It closes when this changes, such as when a question comes. */
  closeOn: string
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
  /** Empty for the one of its settings. */
  onMode(mode: string): void
  /** It opens, so what is known of the engines is read anew. */
  onOpen(): void
}

const {
  id,
  engine,
  isThere,
  modes,
  mode,
  shownMode,
  own,
  chosen,
  isHeld,
  isStarting,
  isSending,
  closeOn,
  refuses,
  onMode,
  onOpen,
}: Props = $props()

const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1)
const title = $derived(visibly(engine))
/** The mode that counts, if somebody chose it or the engine said it. */
const counting = $derived(
  chosen
    ? ([...modes, mode].find((one) => one?.mode === chosen) ?? { mode: chosen })
    : isThere
      ? mode
      : undefined,
)
const how = $derived(counting ? plainly(counting) : shownMode ? wordsOf(shownMode) : 'Mode')
/** Without the name that the engine gives such a mode. The list and the title of the button have it. */
const briefly = $derived(how.startsWith(unsaid) ? unsaid : how)
/** What a conversation that the person begins has before they choose: it stands in the list as chosen. */
const first = $derived(own?.from && own.begins?.mode?.mode)
/** The one that they read before they sent, until the engine has started and says its own. */
const read = $derived.by((): Mode | undefined => {
  if (!isStarting || mode || shownMode?.type !== 'mode') return
  const { type: _, words, ...one } = shownMode
  return { ...one, name: words }
})
const value = $derived(chosen ?? (isThere ? (mode ?? read)?.mode : first) ?? '')
const canChoose = $derived(modes.length > 1)
const isOff = $derived(isStarting || isSending)

interface Row {
  value: string
  name: string
  /** How much it asks, in a few words beside its name. */
  asks: string
  /** What it does, in a sentence. */
  does: string
  isGone?: boolean
}
const rows = $derived.by(() => {
  const all: Row[] = []
  // The engine offers it only in this conversation, which Flab hears later.
  const offered = read && !modes.some((one) => one.mode === read.mode) ? [...modes, read] : modes
  if (isThere ? !mode && !read && !chosen : !modes.some((one) => one.mode === first)) {
    const asks = shownMode ? capital(shortly(shownMode)) : ''
    all.push({ value: '', name: 'As in its settings', asks, does: asks })
  }
  // It is shown, and can't be chosen.
  if (counting && !modes.some((one) => one.mode === counting.mode))
    all.push({
      value: counting.mode,
      name: visibly(counting.name ?? counting.mode),
      asks: 'Not offered now',
      does: `${title} doesn’t offer it now`,
      isGone: true,
    })
  for (const one of offered)
    all.push({
      value: one.mode,
      name: visibly(one.name ?? one.mode),
      asks: saysHowMuch(one) ? plainly(one) : unsaid,
      does: doesIn(one),
    })
  return all
})
/** What else there is to know about it. */
const notes = $derived(
  [
    !counting && shownMode && own && sureness(title, shownMode, own),
    isStarting &&
      canChoose &&
      `You can choose a mode as soon as ${title} has started. To choose before that, take the message back.`,
    isHeld && canChoose && 'Your message still waits. The button beside it sends it.',
  ].filter((one) => typeof one === 'string'),
)

let open = $state(false)
/** The one with the pointer or the keyboard. */
let at = $state<string>()
const told = $derived(rows.find((row) => row.value === (at ?? value)) ?? rows[0])

function choose(event: MouseEvent, row: (typeof rows)[number], close: () => void) {
  if (isOff || row.isGone || refuses(event)) return
  close()
  if (row.value !== value) onMode(row.value)
}

/** The arrows only go through the modes. None of them counts before a press. */
function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
  const all = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="menuitemradio"]')]
  const at = all.indexOf(document.activeElement as HTMLElement)
  const to = {
    ArrowDown: (at + 1) % all.length,
    ArrowUp: (Math.max(at, 0) + all.length - 1) % all.length,
    Home: 0,
    End: all.length - 1,
  }[event.key]
  if (to === undefined) return
  event.preventDefault()
  all[to]?.focus()
}
</script>

<div class={['mode', briefly.length > 16 && (briefly.length > 18 ? 'longest' : 'long')]}>
  <Popped
    id="{id}-list"
    label="Mode"
    about="Mode"
    title={how}
    chooses
    {closeOn}
    width={360}
    {refuses}
    onOpen={() => {
      at = undefined
      onOpen()
    }}
    bind:open
  >
    {#snippet words()}
      <Icon path="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z" size={14} />
      <span class="how wraps">{briefly}<span class="its">{how.slice(briefly.length)}</span></span>
    {/snippet}
    {#snippet children(close)}
      {#if canChoose}
        <div role="menu" tabindex="-1" aria-label="Mode" {onkeydown}>
          {#each rows as row (row.value)}
            {const isChosen = $derived(row.value === value)}
            <button
              type="button"
              class="pop-row"
              role="menuitemradio"
              aria-checked={isChosen}
              aria-disabled={isOff || row.isGone}
              data-first={isChosen || undefined}
              tabindex={isChosen ? 0 : -1}
              onpointerenter={() => (at = row.value)}
              onfocus={() => (at = row.value)}
              onclick={(event) => choose(event, row, close)}
            >
              <span>
                <span class="name">{row.name}</span>{#if isThere && row.value === chosen}<span class="next">, from the next message</span>{/if}
                <small class="does">{row.does}</small>
              </span>
              {#if row.asks && row.asks !== row.name}<span class="asks" aria-hidden="true">{row.asks}</span>{/if}
              {#if isChosen}<Icon path="M5 12.5l4.5 4.5L19 7.5" size={15} />{/if}
            </button>
          {/each}
        </div>
        <!-- At a place of its own, so that no line moves under the pointer. -->
        <p class="told small quiet" aria-hidden="true">{told?.does}</p>
      {:else if shownMode && !(own?.from && shownMode.type === 'unknown')}
        <p>As in its settings: {shortly(shownMode)}</p>
      {/if}
      {#each notes as note (note)}<p class="small quiet">{note}</p>{/each}
    {/snippet}
  </Popped>
</div>

<style>
  /* The words of the mode are never cut. They take two lines before the name of the model is cut, and
     those are no higher than the button. */
  .mode {
    display: flex;
    flex: 0 1000 auto;
    min-width: 0;
  }

  .mode.long {
    min-width: 130px;
  }

  .mode.longest {
    min-width: 160px;
  }

  .mode :global(.opener) {
    gap: 5px;
  }

  .how {
    display: -webkit-box;
    min-width: 0;
    line-height: round(1.25em, 1px);
    text-align: start;
    white-space: normal;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  /* A screen reader still gets what the engine calls it, and the list has it. */
  .its {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .mode :global(.panel .pop-row) {
    font-weight: 400;
  }

  .mode .name {
    font-weight: 600;
  }

  .mode .asks {
    flex: none;
    margin-left: auto;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .mode [aria-checked='true'] .asks {
    color: inherit;
  }

  .told {
    min-height: 2lh;
  }

  /* With a mouse or keys it is below the list, for the one that they are at. A finger is at none
     before it has chosen, so each line has its own. */
  @media (pointer: fine) {
    .mode .does {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }

    .mode :global(.panel .pop-row) {
      position: relative;
    }
  }

  @media not (pointer: fine) {
    .told,
    .mode .asks {
      display: none;
    }
  }

  .mode .next {
    color: var(--flab-text-quiet);
  }

  .mode [aria-checked='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .mode [aria-disabled='true'] {
    cursor: default;
    opacity: 0.6;
  }

  .mode :global(.pop-row svg) {
    flex: none;
  }
</style>
