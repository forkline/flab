<script lang="ts">
/**
 * In the field: how far the agent is with its list of tasks, and on a press the list. The row that it
 * is in has its height without it, so nothing moves when a list arrives, grows or ends. See
 * `docs/decisions/0061-a-conversation.md#the-agents-list-of-tasks`.
 */
import { tick, untrack } from 'svelte'
import { withKeyboard } from '../frames.ts'
import { handBack } from '../hands.ts'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import { howFar, statusOf, type TaskList } from './tasks.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** Nothing while there is none. */
  tasks: TaskList | undefined
  /** It closes when this changes, such as when a question comes. */
  closeOn: string
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
}

const { id, tasks, closeOn, refuses }: Props = $props()

/** The open list keeps its size, between these, so that a list that grows moves nothing in it. */
const least = 200
const most = 420

let button = $state<HTMLButtonElement>()
let panel = $state<HTMLElement>()
let open = $state(false)
/** The height that it got when it opened. */
let tall = most

const far = $derived(howFar(tasks ?? { entries: [] }))
const more = $derived(tasks?.left_out ?? 0)
const said = $derived(
  tasks ? `${far.done} of ${far.of} done` : 'The list is empty now',
)

/** Above the field or below it, where there is more room. It never covers the field. */
function place() {
  if (!panel || !button || !open) return
  const around = (button.closest('[data-field]') ?? button).getBoundingClientRect()
  const above = around.top - 12
  const below = innerHeight - around.bottom - 12
  const isBelow = above < Math.min(least, below)
  const wide = Math.min(360, innerWidth - 16)
  const { left } = button.getBoundingClientRect()
  panel.style.width = `${wide}px`
  panel.style.left = `${Math.max(8, Math.min(left - 8, innerWidth - wide - 8))}px`
  panel.style.height = `${Math.max(0, Math.min(tall, isBelow ? below : above))}px`
  panel.style.top = isBelow ? `${around.bottom + 4}px` : 'auto'
  panel.style.bottom = isBelow ? 'auto' : `${innerHeight - around.top + 4}px`
}

async function show() {
  open = true
  await tick()
  if (!panel) return
  panel.showPopover()
  // What it needs, once its width is set, and no less than leaves room for what is added.
  tall = most
  place()
  panel.style.height = 'auto'
  tall = Math.max(least, Math.min(most, panel.offsetHeight))
  place()
  panel.focus()
}

/** `back`: the keyboard was in it, and goes on from where it came. */
function close(back = false) {
  if (!open) return
  // The button goes with an empty list, once this is closed. The field is beside it.
  const field = button?.closest('[data-field]')?.querySelector('textarea')
  const from = tasks ? button : field
  open = false
  if (back) handBack(from)
}

function onkeydown(event: KeyboardEvent) {
  if (!open || event.key !== 'Escape') return
  event.preventDefault()
  event.stopPropagation()
  close(true)
}

$effect(() => {
  void closeOn
  untrack(() => close(panel?.contains(document.activeElement)))
})
// The field moves when what is around it does.
$effect(() => {
  const around = open && button?.closest('[data-field]')
  if (!around) return
  const moved = new ResizeObserver(place)
  moved.observe(around)
  return () => moved.disconnect()
})
</script>

<svelte:window
  onresize={place}
  onscrollcapture={(event) => !panel?.contains(event.target as Node) && place()}
  onpointerdowncapture={(event) => {
    const at = event.target as Node
    if (!button?.contains(at) && !panel?.contains(at)) close()
  }}
  onblur={() => withKeyboard() instanceof HTMLIFrameElement && close()}
/>

<!-- Once for a screen reader, and not again with each change. -->
<p class="words" role="status">{tasks ? 'The agent has a list of tasks.' : ''}</p>
{#if tasks || open}
  <div
    class="tasks"
    onfocusout={({ currentTarget, relatedTarget }) => {
      if (relatedTarget && !currentTarget.contains(relatedTarget as Node)) close()
    }}
  >
    <button
      bind:this={button}
      type="button"
      class="choice"
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-controls={open ? id : undefined}
      aria-label={tasks ? `Tasks: ${said}` : 'Tasks: none'}
      title={tasks ? `Tasks: ${said}` : undefined}
      {onkeydown}
      onclick={(event) => {
        if (open) return close(true)
        if (!refuses(event)) void show()
      }}
    >
      <Icon path="M11 6h10M11 12h10M11 18h10M3 6l1.5 1.5L7 5M3 12l1.5 1.5L7 11M4 18h2" size={15} />
      <span class="word">Tasks</span>
      <span class="far">{far.done}/{far.of}</span>
    </button>
    {#if open}
      <div
        bind:this={panel}
        {id}
        class="panel"
        popover="manual"
        role="dialog"
        aria-label="The agent’s tasks"
        tabindex="-1"
        {onkeydown}
      >
        <p class="heading"><span>Tasks</span> <span class="quiet">{said}</span></p>
        {#if tasks}
          <ol>
            {#each tasks.entries as task, index (index)}
              {const status = $derived(statusOf(task.status))}
              <li class={status.sign}>
                <span class="sign" aria-hidden="true"></span>
                <span class="text">{visibly(task.text)}</span>
                <span
                  class={[
                    'status',
                    (status.sign === 'todo' || status.sign === 'done') && 'words',
                  ]}
                >
                  {visibly(status.words)}
                </span>
              </li>
            {/each}
          </ol>
          {#if more > 0}<p class="quiet">And {more} more, which Flab doesn’t show.</p>{/if}
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .tasks {
    display: flex;
    flex: none;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .choice:hover,
  .choice[aria-expanded='true'] {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  @media (pointer: coarse), (width < 760px) {
    .choice {
      min-width: 44px;
      min-height: 44px;
    }
  }

  /* Where there is little room, the sign and the numbers say it. */
  @container strip (width < 460px) {
    .word {
      display: none;
    }

    .choice {
      gap: 4px;
      padding: 0 4px;
    }
  }

  .panel {
    position: fixed;
    box-sizing: border-box;
    inset: auto;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 12px 14px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: calc(var(--flab-shape-item) + 2px);
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.2);
    font-size: 13.5px;
    color: var(--flab-text);
    overscroll-behavior: contain;
  }

  .panel:popover-open {
    display: flex;
  }

  .panel > * {
    flex: none;
  }

  p,
  ol {
    margin: 0;
  }

  .quiet {
    color: var(--flab-text-quiet);
  }

  .heading {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 4px 12px;
    font-weight: 600;
  }

  .heading .quiet {
    font-weight: 400;
  }

  ol {
    display: grid;
    gap: 8px;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: 10px;
    align-items: start;
    overflow-wrap: anywhere;
  }

  .sign {
    box-sizing: border-box;
    position: relative;
    width: 14px;
    height: 14px;
    margin-top: 3px;
    border: 1.5px solid var(--flab-text-quiet);
    border-radius: 50%;
  }

  .sign::after {
    position: absolute;
  }

  .doing .sign {
    border-color: var(--flab-selected-text);
  }

  .doing .sign::after {
    inset: 2.5px;
    border-radius: 50%;
    background: var(--flab-selected-text);
    content: '';
  }

  /* A check mark, of two sides of a box. */
  .done .sign::after {
    top: 1px;
    left: 3.5px;
    width: 3px;
    height: 6px;
    border: solid var(--flab-text-quiet);
    border-width: 0 1.5px 1.5px 0;
    content: '';
    rotate: 45deg;
  }

  .cancelled .sign::after {
    top: 4.75px;
    left: 2px;
    width: 7px;
    border-top: 1.5px solid var(--flab-text-quiet);
    content: '';
  }

  .other .sign {
    border-style: dashed;
  }

  .done .text,
  .cancelled .text {
    color: var(--flab-text-quiet);
  }

  .cancelled .text {
    text-decoration: line-through;
  }

  .doing .text {
    font-weight: 600;
  }

  .status {
    grid-column: 2;
    color: var(--flab-text-quiet);
    font-size: 12px;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    margin: 0;
    clip-path: inset(50%);
  }
</style>
