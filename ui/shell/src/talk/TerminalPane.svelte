<script lang="ts">
/**
 * The terminals of a conversation, below it. They are a part of Flab and no tool: nothing that a tool
 * draws or asks for gets here. See `docs/decisions/0110-a-terminal-is-a-part-of-flab.md`.
 */
import type { Theme } from '@forkline/flab-tool/protocol'
import { onDestroy, tick, untrack } from 'svelte'
import { on } from 'svelte/events'
import { MediaQuery } from 'svelte/reactivity'
import Icon from '../Icon.svelte'
import { chosenKeys } from '../keys.svelte.ts'
import { shortcut } from '../keys.ts'
import { visibly } from '../visibly.ts'
import { createKeyboardGuard } from './keyboard.ts'
import type { StillRunning, Talks, Terminal } from './source.ts'
import { TerminalLine } from './terminal-line.ts'
import type { Screen } from './terminal-screen.ts'
import type { Terminals } from './terminals.svelte.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  terminals: Terminals
  talks: Talks
  theme: Theme
  /** Where the keyboard goes when it is hidden. */
  onLeave(): void
}

const { id, terminals, talks, theme, onLeave }: Props = $props()

const heightKey = 'terminal-height'
const lowest = 120
/** So much of the conversation stays in sight. */
const above = 200
const step = 24

const phone = new MediaQuery('width < 760px')

let pane = $state<HTMLElement>()
let screens = $state<HTMLElement>()
let early = $state<HTMLTextAreaElement>()
let height = $state(Number(localStorage.getItem(heightKey)) || 280)
/** How much there is at most, as the panel is now. */
let most = $state(1_000)
/** What a person sees of a phone’s screen while its keyboard is open. */
let seen = $state.raw<{ top: number; height: number }>()

const lines = new Map<string, TerminalLine>()
/** One whose screen is being made. */
const coming = new Set<string>()
/** The letters that were typed before there was a screen. */
let isReady = $state(false)
let hasRoom = $state(false)
let isAwake = $state(document.visibilityState === 'visible')
/** On a phone, nothing beside it can be seen. */
const coversAll = $derived(terminals.isOpen && phone.current)
const isSeen = $derived(terminals.isOpen && hasRoom && isAwake)

const front = $derived(terminals.list.find((one) => one.id === terminals.shown))
const ownName = ({ title, shell }: Terminal) =>
  visibly(title) || visibly(shell.split('/').at(-1) ?? '') || 'Terminal'
/** Two with the same name get a number. */
function nameOf(one: Terminal) {
  const name = ownName(one)
  const same = terminals.list.filter((other) => ownName(other) === name)
  return same.length > 1 ? `${name} ${same.findIndex(({ id }) => id === one.id) + 1}` : name
}
const hides = $derived(chosenKeys.of('terminal'))
const label = $derived(`Terminal. ${hides} hides it and goes back to the message.`)
$effect(() => {
  const [said, keys] = [label, hides]
  untrack(() => {
    for (const line of lines.values()) line.screen.name(said, keys)
  })
})
const isFull = $derived(terminals.list.length >= terminals.most)

/** The library comes only now. */
async function makeScreen(onInput: (data: string, isAnswer: boolean) => void) {
  const { createScreen, lettersOf } = await import('./terminal-screen.ts')
  await lettersOf(theme)
  if (!screens) return
  const host = document.createElement('div')
  host.className = 'terminal-host'
  screens.append(host)
  const screen = createScreen(host, { theme, onInput })
  screen.name(label, hides)
  // Also below the last row.
  host.addEventListener('click', () => screen.focus())
  return { screen, host }
}

/** Every screen has all of the room, and one is in front. */
function bring(host: HTMLElement | undefined) {
  for (const one of screens?.children ?? []) one.toggleAttribute('data-front', one === host)
}

const hosts = new WeakMap<TerminalLine, HTMLElement>()
const hostOf = (line: TerminalLine) => hosts.get(line)

function connect(terminal: Terminal, screen: Screen, host: HTMLElement, isNew: boolean) {
  const line = new TerminalLine(talks, terminal, screen, isNew, {
    piece(piece) {
      terminals.heard(terminal.id, piece)
      // Who said `exit` is done with it. Any other end is there to be read.
      const isMeant = piece.ended?.code === 0 || performance.now() - line.typedAt < 3_000
      if (piece.ended && isMeant) void close(terminal.id)
    },
    gone: () => drop(terminal.id),
    problem: (problem) => {
      terminals.problem = problem
    },
  })
  lines.set(terminal.id, line)
  hosts.set(line, host)
  return line
}

/** Nobody pressed a key in it yet, and already no tool may take the keyboard. */
function enter(screen: Screen) {
  screen.focus()
  if (document.activeElement instanceof HTMLElement)
    keyboard.brought(document.activeElement, performance.now())
}

/** What was typed meanwhile goes into the shell, and so does the keyboard. */
function goTo(line: TerminalLine) {
  const typed = take()
  if (typed) line.type(typed)
  if (document.activeElement === early || isCalled) enter(line.screen)
  isCalled = false
  isReady = true
}
/** Somebody asked for the keyboard here, before there was something to give it to. */
let isCalled = false

function take() {
  const typed = early?.value.replaceAll('\n', '\r') ?? ''
  if (early) early.value = ''
  return typed
}

function type(line: TerminalLine, data: string, isAnswer: boolean) {
  const one = terminals.list.find((terminal) => terminal.id === line.id)
  if (!one?.ended) return line.type(data, isAnswer)
  // Nothing reads it any more. What ends a shell puts this away.
  if (data === '\r' || data === '\x04') void close(line.id)
}

/** A new one, with its screen first, as the shell begins in its size. */
async function open() {
  if (terminals.isOpening || isFull) return
  terminals.isOpening = true
  await make()
  terminals.isOpening = false
  look()
}

async function make() {
  /** What is typed before the shell is there. */
  let before = ''
  let line: TerminalLine | undefined
  const made = await makeScreen((data, isAnswer) => {
    if (line) type(line, data, isAnswer)
    else if (!isAnswer) before += data
  }).catch(() => undefined)
  if (!made) {
    terminals.problem = 'The terminal didn’t load. Load the page again.'
    return
  }
  const { screen, host } = made
  bring(host)
  screen.fit()
  before = take() + before
  if (document.activeElement === early || isCalled) enter(screen)
  const terminal = await terminals.add(screen.size)
  if (!terminal) {
    screen.close()
    host.remove()
    return
  }
  line = connect(terminal, screen, host, true)
  if (before) line.type(before)
}

/** The one in front has a screen, and only that one reads on. */
function look() {
  const { shown, list } = terminals
  for (const [other, line] of lines) if (other !== shown || !isSeen) line.follow(false)
  const terminal = list.find((one) => one.id === shown)
  // The keyboard is for the one that comes.
  if (!terminal || !isSeen || terminals.isOpening) return
  const line = lines.get(terminal.id)
  if (!line) return void show(terminal)
  bring(hostOf(line))
  line.follow(true)
  goTo(line)
}

/** One that was there before this page, or that another window opened. */
async function show(terminal: Terminal) {
  if (coming.has(terminal.id)) return
  coming.add(terminal.id)
  let line: TerminalLine | undefined
  const made = await makeScreen((data, isAnswer) => {
    if (line) type(line, data, isAnswer)
  }).catch(() => undefined)
  coming.delete(terminal.id)
  if (!made) {
    terminals.problem = 'The terminal didn’t load. Load the page again.'
    return
  }
  line = connect(terminal, made.screen, made.host, false)
  look()
}

function drop(closed: string) {
  const line = lines.get(closed)
  const hadKeyboard = line?.screen.hasFocus === true
  lines.delete(closed)
  if (line) {
    const host = hostOf(line)
    line.close()
    host?.remove()
  }
  terminals.drop(closed)
  if (!hadKeyboard) return
  if (terminals.isOpen) isCalled = true
  else onLeave()
}

async function close(closed: string) {
  const had = pane?.contains(document.activeElement)
  await terminals.close(closed)
  if (terminals.list.some((one) => one.id === closed)) return
  drop(closed)
  if (!had) return
  if (!terminals.isOpen) return onLeave()
  isCalled = true
  look()
}

/** Somebody showed it. */
async function called() {
  isCalled = true
  isReady = terminals.list.length > 0 && lines.has(terminals.shown ?? '')
  await tick()
  if (isReady) return look()
  // What they type from now on is for the shell.
  early?.focus({ preventScroll: true })
  if (early) keyboard.brought(early, performance.now())
  await terminals.ready()
  // The list can be older than the last look.
  if (terminals.list.length === 0) await open()
  else look()
}

// Not for what was before this panel showed the conversation.
let [calls, leaves] = untrack(() => [terminals.calls, terminals.leaves])
$effect(() => {
  if (terminals.calls === calls) return
  calls = terminals.calls
  untrack(() => void called())
})
$effect(() => {
  if (terminals.leaves === leaves) return
  leaves = terminals.leaves
  untrack(onLeave)
})
$effect(() => void untrack(() => terminals.ready()))

$effect(() => {
  void [terminals.shown, terminals.list, terminals.isOpening, isSeen]
  untrack(() => {
    // Another window closed it while this one didn't look.
    for (const one of lines.keys())
      if (!terminals.list.some((terminal) => terminal.id === one)) drop(one)
    look()
  })
})
$effect(() => {
  const now = theme
  untrack(() => {
    for (const line of lines.values()) void line.screen.setTheme(now).then(() => fit())
  })
})

const fit = () => {
  if (isSeen) lines.get(terminals.shown ?? '')?.fit()
}
$effect(() => {
  if (!screens || !pane) return
  const panel = pane.parentElement
  const measure = () => {
    hasRoom = (screens?.clientHeight ?? 0) > 0
    most = Math.max(lowest, (panel?.clientHeight ?? innerHeight) - above)
    fit()
  }
  const sizes = new ResizeObserver(measure)
  sizes.observe(screens)
  if (panel) sizes.observe(panel)
  return () => sizes.disconnect()
})
$effect(() => {
  if (!phone.current || !visualViewport) return
  const view = visualViewport
  const measure = () => {
    seen = { top: view.offsetTop, height: view.height }
  }
  measure()
  const offs = (['resize', 'scroll'] as const).map((type) => on(view, type, measure))
  return () => {
    seen = undefined
    for (const off of offs) off()
  }
})
onDestroy(() => {
  for (const line of lines.values()) line.close()
})

// A tool can't take the keyboard out of the terminal: what somebody types here can be a password. After
// a press on the screen, the keyboard is in its field, which is no part of what was pressed.
const keyboard = createKeyboardGuard(() => pane)
$effect(() => {
  const elsewhere = ({ target }: Event) => {
    if (!pane?.contains(target as Node | null)) keyboard.left()
  }
  const offs = (['pointerdown', 'keydown'] as const).map((type) =>
    on(window, type, elsewhere, { capture: true }),
  )
  return () => {
    for (const off of offs) off()
  }
})

function setHeight(now: number) {
  height = Math.round(Math.min(Math.max(now, lowest), most))
  localStorage.setItem(heightKey, String(height))
}

function drag(event: PointerEvent & { currentTarget: HTMLElement }) {
  if (event.button !== 0) return
  const edge = event.currentTarget
  edge.setPointerCapture(event.pointerId)
  const from = (pane?.offsetHeight ?? height) + event.clientY
  const off = on(edge, 'pointermove', ({ clientY }) => setHeight(from - clientY))
  const done = () => {
    off()
    edge.removeEventListener('pointerup', done)
    edge.removeEventListener('pointercancel', done)
  }
  edge.addEventListener('pointerup', done)
  edge.addEventListener('pointercancel', done)
}

function resize(event: KeyboardEvent) {
  const now = { ArrowUp: height + step, ArrowDown: height - step, Home: lowest, End: most }[
    event.key
  ]
  if (now === undefined) return
  event.preventDefault()
  setHeight(now)
}

/** The arrows go from tab to tab. */
function move(event: KeyboardEvent) {
  const { list, shown } = terminals
  const at = list.findIndex((one) => one.id === shown)
  const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: list.length - 1 }[event.key]
  if (to === undefined) return
  event.preventDefault()
  terminals.shown = list.at(to % list.length)?.id
  void tick().then(() => document.getElementById(`${id}-tab-${terminals.shown}`)?.focus())
}

function choose(terminal: Terminal) {
  isCalled = true
  terminals.shown = terminal.id
  look()
}

const screenInFront = () => lines.get(terminals.shown ?? '')?.screen
/** What a phone has no key for. */
const keys: [words: string, label: string, press: (screen: Screen) => void][] = [
  ['Esc', 'Escape', (screen) => screen.input('\x1b')],
  ['Tab', 'Tab', (screen) => screen.input('\t')],
  ['Ctrl C', 'Control and C', (screen) => screen.input('\x03')],
  ['←', 'Left', (screen) => screen.arrow('D')],
  ['↑', 'Up', (screen) => screen.arrow('A')],
  ['↓', 'Down', (screen) => screen.arrow('B')],
  ['→', 'Right', (screen) => screen.arrow('C')],
]

const ended = $derived.by(() => {
  const { ended } = front ?? {}
  if (!ended) return
  return ended.signal === undefined
    ? `The shell ended with ${ended.code ?? 'an unknown code'}.`
    : `The shell was ended by signal ${ended.signal}.`
})

const mostNamed = 3
const stillWords = (still: StillRunning[]) =>
  still
    .slice(0, mostNamed)
    .map(({ command, pid }) => `${visibly(command).slice(0, 120)} (${pid})`)
    .join(', ') + (still.length > mostNamed ? ` and ${still.length - mostNamed} more` : '')
</script>

<svelte:window
  onfocus={() => {
    void terminals.read()
    fit()
  }}
  onblur={keyboard.takeBack}
/>
<svelte:document onvisibilitychange={() => (isAwake = document.visibilityState === 'visible')} />

{#snippet stillThere()}
  {#if terminals.still.length > 0}
    <button onclick={() => (terminals.still = [])}>
      <span>
        Still running: <code>{stillWords(terminals.still)}</code>. Flab leaves
        {terminals.still.length === 1 ? 'it' : 'them'} alone.
      </span>
      <Icon path="M6 6l12 12M18 6L6 18" size={14} />
      <span class="unseen">Hide</span>
    </button>
  {/if}
{/snippet}

<!-- Always there, so that a screen reader says it when it appears. It stays when the last one closes. -->
<div class="still" role="status">
  {#if !coversAll}{@render stillThere()}{/if}
</div>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<section
  bind:this={pane}
  class="terminals"
  aria-label="Terminal"
  tabindex="-1"
  hidden={!terminals.isOpen}
  style:height={phone.current ? seen && `${seen.height}px` : `${height}px`}
  style:top={phone.current ? `${seen?.top ?? 0}px` : undefined}
  onkeydowncapture={keyboard.touch}
  onpointerdowncapture={keyboard.touch}
  onfocusin={keyboard.touch}
>
  {#if !phone.current}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- biome-ignore lint/a11y/useSemanticElements: the arrows and the mouse move it -->
    <div
      class="edge"
      role="separator"
      tabindex="0"
      aria-orientation="horizontal"
      aria-label="Height of the terminal"
      aria-valuemin={lowest}
      aria-valuemax={most}
      aria-valuenow={Math.min(height, most)}
      onpointerdown={drag}
      onkeydown={resize}
    ></div>
  {/if}
  <div class={['bar', terminals.list.length < 2 && !phone.current && 'floats']}>
    {#if phone.current}
      <button class="icon" aria-label="Back to the conversation" onclick={() => terminals.hide()}>
        <Icon path="M15 5l-7 7 7 7" />
      </button>
    {/if}
    {#if terminals.list.length > 1}
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <div class="tabs" role="tablist" aria-label="Terminals" onkeydown={move}>
        {#each terminals.list as terminal (terminal.id)}
          <button
            id="{id}-tab-{terminal.id}"
            role="tab"
            aria-selected={terminal.id === terminals.shown}
            aria-controls="{id}-screens"
            tabindex={terminal.id === terminals.shown ? 0 : -1}
            title={nameOf(terminal)}
            onclick={() => choose(terminal)}
          >
            <span>{nameOf(terminal)}</span>
          </button>
        {/each}
      </div>
    {:else if phone.current}
      <strong>{front ? nameOf(front) : 'Terminal'}</strong>
    {/if}
    <div class="does">
      <button
        class="icon"
        aria-label="New terminal"
        aria-disabled={isFull || terminals.isOpening}
        title={isFull ? `A conversation has at most ${terminals.most} terminals` : 'New terminal'}
        onclick={() => {
          isCalled = true
          void open()
        }}
      >
        <Icon path="M12 6v12M6 12h12" size={16} />
      </button>
      <button
        class="icon"
        aria-label="Close this terminal"
        title="Close this terminal, which ends its shell"
        disabled={!front}
        onclick={() => front && void close(front.id)}
      >
        <Icon path="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12M10.5 11v4.5M13.5 11v4.5" size={16} />
      </button>
      {#if !phone.current}
        <button
          class="icon"
          aria-label="Hide the terminal"
          title="Hide the terminal ({hides}). Its shell goes on."
          onclick={() => terminals.hide()}
        >
          <Icon path="M6 6l12 12M18 6L6 18" size={16} />
        </button>
      {/if}
    </div>
  </div>
  <!-- biome-ignore lint/a11y/useSemanticElements: it isn’t a set of form fields -->
  <div
    id="{id}-screens"
    class="screens"
    role="group"
    aria-label={front ? nameOf(front) : 'Terminal'}
    bind:this={screens}
  ></div>
  {#if !isReady}
    <textarea
      bind:this={early}
      class="early"
      aria-label={label}
      aria-keyshortcuts={shortcut(hides)}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
    ></textarea>
  {/if}
  <div class="still" role="status">
    {#if coversAll}{@render stillThere()}{/if}
  </div>
  <div class="said" role="status">
    {#if terminals.problem}
      <p class="wrong">{terminals.problem}</p>
    {/if}
    {#if ended && front}
      <p>
        {ended} Enter closes the terminal.
        <button onclick={() => front && void close(front.id)}>Close</button>
      </p>
    {/if}
  </div>
  {#if phone.current && front}
    <div class="keys" role="toolbar" aria-label="Keys">
      {#each keys as [words, name, press] (words)}
        <!-- The keyboard of the phone stays open. -->
        <button
          aria-label={name}
          onpointerdown={(event) => event.preventDefault()}
          onclick={() => {
            const screen = screenInFront()
            if (screen) press(screen)
          }}
        >
          {words}
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .terminals {
    position: relative;
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-height: 120px;
    border-top: 1px solid var(--flab-line);
    border-radius: 0 0 var(--flab-shape-panel) var(--flab-shape-panel);
    outline: none;
    background: var(--flab-panel);
  }

  .terminals[hidden] {
    display: none;
  }

  /* Wider than the line that it is, so that a hand finds it. */
  .edge {
    position: absolute;
    z-index: 3;
    inset: -5px 0 auto;
    height: 9px;
    cursor: row-resize;
    touch-action: none;
  }

  .edge::after {
    content: '';
    position: absolute;
    inset: 3px 0 auto;
    height: 3px;
    background: var(--flab-accent-fill);
    opacity: 0;
    transition: opacity 120ms;
  }

  .edge:hover::after,
  .edge:focus-visible::after,
  .edge:active::after {
    opacity: 1;
  }

  .edge:focus-visible {
    outline: none;
  }

  .bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 4px 8px 0 calc(var(--flab-space-panel) - 8px);
  }

  button {
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    min-height: 28px;
    border-radius: var(--flab-shape-item);
  }

  .icon[aria-disabled='true'],
  .icon:disabled {
    opacity: 0.5;
  }

  .does {
    display: flex;
    flex: none;
    margin-left: auto;
  }

  /* One terminal needs no row of its own for this. */
  .floats {
    position: absolute;
    z-index: 2;
    top: 8px;
    right: 24px;
    min-height: 0;
    padding: 0;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
  }

  .tabs {
    display: flex;
    flex: 0 1 auto;
    gap: 2px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tabs button {
    flex: 0 1 auto;
    min-width: 64px;
    max-width: 200px;
    min-height: 28px;
    padding: 0 10px;
    border-radius: var(--flab-shape-item);
    font-weight: 500;
  }

  .tabs button > span,
  strong {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tabs button[aria-selected='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text);
  }

  strong {
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .screens {
    position: relative;
    flex: 1;
    min-height: 0;
    cursor: text;
  }

  .screens > :global(.terminal-host) {
    position: absolute;
    inset: 8px 4px 8px var(--flab-space-panel);
    visibility: hidden;
  }

  .screens > :global(.terminal-host[data-front]) {
    visibility: visible;
  }

  .screens :global(.xterm-viewport) {
    background-color: transparent;
  }

  /* It catches what is typed in the moment before the screen is there. */
  .early {
    position: absolute;
    top: 0;
    left: 0;
    width: 1px;
    height: 1px;
    padding: 0;
    border: 0;
    opacity: 0;
    resize: none;
  }

  .said:empty,
  .still:empty {
    display: none;
  }

  .said p {
    margin: 0;
    padding: 4px var(--flab-space-panel) 10px;
    color: var(--flab-text-quiet);
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .said .wrong {
    color: var(--flab-attention-text);
  }

  .said button {
    min-height: 28px;
    padding: 0 8px;
    color: var(--flab-selected-text);
  }

  .still > button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    min-height: 32px;
    padding: 6px var(--flab-space-panel);
    border-radius: 0;
    font-weight: 400;
    text-align: left;
  }

  .still > button > span:first-child {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .still > button > :global(svg) {
    flex: none;
  }

  .still code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .keys {
    display: flex;
    flex: none;
    border-top: 1px solid var(--flab-line);
  }

  .keys button {
    flex: 1;
    min-height: 44px;
    border-radius: 0;
  }

  @media (pointer: coarse), (width < 760px) {
    .icon,
    .tabs button,
    .said button,
    .still > button {
      min-width: 44px;
      min-height: 44px;
    }
  }

  @media (width < 760px) {
    .terminals {
      position: fixed;
      z-index: 20;
      inset: 0 0 auto;
      height: 100dvh;
      border: 0;
      border-radius: 0;
    }

    .bar {
      min-height: 52px;
      padding: 4px 8px;
      border-bottom: 1px solid var(--flab-line);
    }

    .screens > :global(.terminal-host) {
      inset: 8px 0 4px 12px;
    }
  }
</style>
