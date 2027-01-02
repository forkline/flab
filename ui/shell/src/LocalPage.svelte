<script lang="ts">
/**
 * The page of a server on this computer, in the place where a change is shown. It isn't Flab's: a page
 * without a script holds it, whose policy names this one server. See `docs/decisions/0111`.
 */
import { onMount, untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import Framed from './Framed.svelte'
import { withKeyboard } from './frames.ts'
import Icon from './Icon.svelte'
import { widths } from './local-page.ts'
import { guardsKeyboard } from './offline.ts'
import Panel from './Panel.svelte'
import { type Comments, scriptKey } from './point/marks.ts'
import PointSheet from './point/PointSheet.svelte'
import pageHelper from './point/page-helper.js?raw'
import { PageSays } from './point/page-says.svelte.ts'
import { type Box, type OnPage, type Part, type Spot, textOf, titleOf } from './point/spot.ts'
import { openWindow } from './press.ts'
import { guardAgainst } from './preview-keyboard.ts'
import { mayStop, pressedIn } from './talk/keyboard.ts'

interface Props {
  id: number
  address: string
  api: FlabApi
  flows: boolean
  /** The one that it is beside, if it has begun. Its agent may look at the page too. */
  conversation: string | undefined
  /** Of that conversation. */
  comments: Comments | undefined
  /** The place that somebody wants to see again. */
  mark: OnPage | undefined
  onMarked(): void
  onSettled(): void
  /** It took the keyboard again and again. */
  onGreedy(): void
  onClose(): void
}

const {
  id,
  address,
  api,
  flows,
  conversation,
  comments,
  mark,
  onMarked,
  onSettled,
  onGreedy,
  onClose,
}: Props = $props()

const server = $derived(new URL(address).host)
/** What is in the place of the page. */
type Instead = 'flab' | 'silent' | 'framing' | 'led' | 'greedy' | { failed: string }
let instead = $state.raw<Instead>()
let holder = $state<string>()
/** The page went somewhere on its server by itself, and only it knows where. */
let moved = $state(false)
let width = $state<keyof typeof widths>()
const room = $state({ width: 0, height: 0 })
let tries = 0
/** The frame with the page, and how often a page was loaded in it. */
let shownIn = $state.raw<{ frame: HTMLIFrameElement; loads: number }>()

const words = $derived.by((): { text: string; again?: string } => {
  if (typeof instead === 'object') return { text: instead.failed, again: 'Try again' }
  switch (instead) {
    case 'flab':
      return { text: 'This is the address of Flab itself. It isn’t shown inside Flab.' }
    case 'silent':
      return {
        text: `Nothing answers at ${server}. The server may have stopped, or it is still starting.`,
        again: 'Try again',
      }
    case 'framing':
      return { text: `The page at ${server} doesn’t allow others to show it, so Flab can’t either.` }
    case 'led':
      return {
        text: `The page wanted to go to another address. Only what is at ${server} is shown here.`,
        again: 'Back to the page',
      }
    case 'greedy':
      return {
        text: 'Flab closed this page. It kept taking the keyboard.',
        again: 'Show it again',
      }
    default:
      return { text: `Loading ${server}…` }
  }
})

/** The conversation whose agent knows of this page. */
let told: string | undefined
// The page can be there before its conversation is. With another conversation, it goes.
$effect(() => {
  if (!holder || !conversation || told) return
  told = conversation
  // If this fails, the agent hears that no page is open, and the person can load the page again.
  void api.localPage?.(address, conversation).catch(() => {})
})

async function load() {
  const mine = ++tries
  clear()
  told = conversation
  try {
    const answer = await api.localPage?.(address, conversation)
    if (mine !== tries || !answer) return
    if (answer.refused) instead = answer.refused
    else holder = answer.id
  } catch (error) {
    if (mine === tries) instead = { failed: error instanceof Error ? error.message : String(error) }
  }
}

function clear() {
  ;[holder, instead, moved, shownIn, isPointing] = [undefined, undefined, false, undefined, false]
}

function stop(why: Instead) {
  clear()
  instead = why
}

/** Puts the page into its holder, once this listens for what the holder's policy stops. */
function hold(frame: HTMLIFrameElement) {
  const fill = () => {
    const held = frame.contentDocument
    const inner = held?.querySelector('iframe')
    const shown = inner?.dataset.address
    if (!held || !inner || !shown) return stop({ failed: 'Flab’s page for it is gone.' })
    held.addEventListener('securitypolicyviolation', () => stop('led'))
    let loads = 0
    inner.addEventListener('load', () => {
      loads++
      moved = loads > 1
      shownIn = { frame: inner, loads }
    })
    inner.src = shown
  }
  frame.addEventListener('load', fill, { once: true })
  mayStop(frame, () => {
    stop('greedy')
    onGreedy()
  })
  /*
   * No script of Flab's is in there that tells of a press. But who went there with the pointer after
   * their last key means to press something there. Where the page can take the keyboard without a press,
   * that says nothing, and `guardAgainst` looks who has it.
   */
  let isOver = false
  const enter = () => (isOver = true)
  const leave = () => (isOver = false)
  const went = (event: Event) => {
    if (guardsKeyboard && isOver && withKeyboard() === frame) pressedIn(frame, event.timeStamp)
  }
  frame.addEventListener('pointerenter', enter)
  frame.addEventListener('pointerleave', leave)
  addEventListener('keydown', leave, true)
  addEventListener('blur', went, true)
  const end = guardAgainst(frame, () => document.getElementById(`slot-${id}`) ?? undefined)
  return () => {
    end()
    removeEventListener('keydown', leave, true)
    removeEventListener('blur', went, true)
  }
}

onMount(() => {
  void untrack(load)
  onSettled()
})

const scale = $derived(width ? Math.min(1, room.width / widths[width]) : 1)
const size = $derived(
  width && room.width > 0
    ? `width: ${widths[width]}px; height: ${room.height / scale}px; transform: scale(${scale})`
    : 'width: 100%; height: 100%',
)
const look = (which: keyof typeof widths) => (width = width === which ? undefined : which)
const openOutside = () => openWindow(address)

// Pointing at a part of it

let isPointing = $state(false)
let pointButton = $state<HTMLElement>()
/** As it is on the screen, so smaller than the page believes. */
const inSight = $derived({
  width: width ? widths[width] * scale : room.width,
  height: room.height,
})
const view = $derived([inSight.width / scale, inSight.height / scale] as const)

/** What the page says, as long as somebody wants to know. */
let says = $state.raw<PageSays>()
const wantsToKnow = $derived(isPointing || mark !== undefined)
$effect(() => {
  const page = shownIn?.frame.contentWindow
  const at = shownIn?.frame.dataset.address
  if (!wantsToKnow || !page || !at) return
  const asked = new PageSays(page, new URL(at).origin, () => view)
  says = asked
  return () => {
    asked.close()
    says = undefined
  }
})

function leavePointing() {
  isPointing = false
  pointButton?.focus({ preventScroll: true })
}

// With the message, what was pointed at is gone, and the page is there to be used again.
let waited = 0
$effect(() => {
  const now = comments?.waiting.length ?? 0
  if (now === 0 && waited > 0) isPointing = false
  waited = now
})

async function comment(key: string, words: string, box: Box, part: Part | undefined) {
  const spot: Spot = { address, moved, view, box, part }
  const on: OnPage = { address, view, width, box, selector: part?.selector }
  return comments?.add({ key, comment: words, title: titleOf(spot), text: textOf(spot) }, on)
}

const hasAsked = $derived(comments?.waiting.some(({ key }) => key === scriptKey))
const askForScript = async () =>
  comments?.add({
    key: scriptKey,
    title: 'The script that names an element',
    text: pageHelper,
    comment:
      'Add this script to the page, for development only. It tells Flab which element I point at.',
  })

/** Where the place is now. */
let marked = $state.raw<Box>()
$effect(() => {
  const { frame } = shownIn ?? {}
  if (!mark || !frame || room.width === 0) return
  const wanted = mark
  if (width !== wanted.width) width = wanted.width
  let isOver = false
  void (async () => {
    await says?.known
    const part = wanted.selector ? await says?.find(wanted.selector) : undefined
    if (isOver) return
    marked = part?.box ?? wanted.box
    onMarked()
  })()
  return () => (isOver = true)
})
$effect(() => {
  if (!marked) return
  const gone = setTimeout(() => (marked = undefined), 2_500)
  return () => clearTimeout(gone)
})
</script>

<Panel
  id="slot-{id}"
  tabindex={-1}
  title="The page at {server}"
  heading={moved ? server : address.replace(/^http:\/\//, '').replace(/\/$/, '')}
  class="local-page"
  style={flows ? 'height: 560px' : undefined}
>
  {#snippet buttons()}
    <div class="menu">
      {#if comments}
        <button
          class="point"
          title="Point at a part of the page, and write what should change there"
          aria-pressed={isPointing}
          aria-disabled={shownIn === undefined}
          bind:this={pointButton}
          onclick={() => {
            if (shownIn) isPointing = !isPointing
          }}>Point</button
        >
      {/if}
      <button aria-label="Load it again" title="Load it again" onclick={load}>
        <Icon path="M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5" />
      </button>
      <!-- On a phone it is that already, and the address needs the room. -->
      {#if width === 'phone' || room.width > widths.phone}
        <button
          aria-label="As wide as a phone"
          title="As wide as a phone"
          aria-pressed={width === 'phone'}
          onclick={() => look('phone')}
        >
          <Icon path="M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM11 18h2" />
        </button>
      {/if}
      <button
        aria-label="As wide as a desktop"
        title="As wide as a desktop"
        aria-pressed={width === 'desktop'}
        onclick={() => look('desktop')}
      >
        <Icon path="M4 5h16v11H4zM9 20h6M12 16v4" />
      </button>
      <button aria-label="Open in your browser" title="Open in your browser" onclick={openOutside}>
        <Icon path="M14 5h5v5M19 5l-8 8M17 14v5H5V7h5" />
      </button>
    </div>
    <button class="close" aria-label="Close the page at {server}" onclick={onClose}>
      <Icon path="M6 6l12 12M18 6L6 18" />
    </button>
  {/snippet}

  <div
    class={['room', holder !== undefined && 'shows']}
    bind:clientWidth={room.width}
    bind:clientHeight={room.height}
  >
    {#if holder !== undefined}
      <div class="sheet" style={size} inert={isPointing}>
        <Framed
          src="/local-page/{holder}"
          title="The page at {server}"
          onFrame={hold}
          style="width: 100%; height: 100%"
        />
      </div>
    {/if}
    {#if isPointing && comments}
      <PointSheet
        left={(room.width - inSight.width) / 2}
        {...inSight}
        {scale}
        {says}
        waiting={comments.waiting}
        onAdd={comment}
        onHelp={hasAsked ? undefined : askForScript}
        onLeave={leavePointing}
      />
    {:else if marked}
      {const [x, y, wide, high] = $derived(marked)}
      <div
        class={['mark', wide + high === 0 && 'round']}
        style:left="{(room.width - inSight.width) / 2 + x * scale}px"
        style:top="{y * scale}px"
        style:width="{wide * scale}px"
        style:height="{high * scale}px"
      ></div>
    {/if}
    <!-- Always there, so that a screen reader says it when it appears. -->
    <div class={['instead', instead === undefined && 'soon']} role="status">
      {#if holder === undefined}
        <p>{words.text}</p>
        {#if instead !== undefined}
          <div class="ways">
            {#if words.again}<button class="flab-act" onclick={load}>{words.again}</button>{/if}
            <button class="flab-act" onclick={openOutside}>Open in your browser</button>
          </div>
        {/if}
      {/if}
    </div>
  </div>
</Panel>

<style>
  .menu {
    display: flex;
    flex: none;
    gap: 2px;
    margin-right: -6px;
  }

  .menu button,
  .close {
    display: grid;
    flex: none;
    place-items: center;
    width: 34px;
    min-height: 34px;
    padding: 0;
    border-radius: min(8px, var(--flab-shape-item));
    background: none;
    color: var(--flab-text-quiet);
  }

  .menu button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .menu .point {
    width: auto;
    padding: 0 10px;
    font-size: 13px;
    font-weight: 600;
  }

  .close {
    width: 44px;
    min-height: 44px;
    margin-right: calc(-1 * min(12px, var(--flab-space-panel)));
  }

  @media (pointer: coarse) {
    .menu {
      gap: 0;
    }

    .menu button {
      width: 40px;
      min-height: 44px;
    }

    .menu .point {
      width: auto;
    }
  }

  /* What is in it isn't Flab's, so it lies in the panel like a picture, with an edge all around. */
  .room {
    position: relative;
    display: flex;
    flex: 1;
    justify-content: center;
    min-height: 0;
    margin: 6px 10px 10px;
    overflow: hidden;
    border: 1px solid var(--flab-line);
    border-radius: min(8px, var(--flab-shape-item));
    background: var(--flab-quiet);
  }

  .sheet {
    flex: none;
    background: #fff;
    transform-origin: top center;
  }

  .mark {
    position: absolute;
    box-sizing: border-box;
    border: 2px solid var(--flab-accent-fill);
    border-radius: 4px;
    background: color-mix(in srgb, var(--flab-accent-fill) 14%, transparent);
    pointer-events: none;
  }

  .mark.round {
    min-width: 28px;
    min-height: 28px;
    border-radius: 50%;
    transform: translate(-50%, -50%);
  }

  .instead {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 14px;
    max-width: 40ch;
    padding: 20px;
    color: var(--flab-text-quiet);
    text-align: center;
    overflow-wrap: anywhere;
  }

  .shows .instead {
    display: none;
  }

  /* Mostly the page is there before anybody could read that it loads. */
  .soon p {
    animation: come 0s 0.6s both;
  }

  @keyframes come {
    from {
      visibility: hidden;
    }
  }

  .ways {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
</style>
