<script lang="ts">
import { type Command, findCommands } from './commands.ts'

interface Props {
  commands: Command[]
  onRun(): void
  onClose(): void
}

const { commands, onRun, onClose }: Props = $props()

let dialog = $state<HTMLDialogElement>()
let query = $state('')
let chosen = $state(0)
const found = $derived(findCommands(commands, query))

let closed = false

/** The dialog's own event comes a moment later, too late for someone who opens it again. */
function close() {
  if (closed) return
  closed = true
  dialog?.close()
  onClose()
}

function run(command: Command | undefined) {
  if (!command) return
  // Closing first gives the keyboard back, and the command may then move it.
  close()
  onRun()
  command.run()
}

function onkeydown(event: KeyboardEvent) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step && found.length) {
    chosen = (chosen + step + found.length) % found.length
    document.getElementById(`command-${chosen}`)?.scrollIntoView({ block: 'nearest' })
  } else if (event.key === 'Enter') {
    run(found[chosen])
  } else {
    return
  }
  event.preventDefault()
}
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => element.showModal()}
  aria-label="Commands"
  closedby="any"
  onclose={close}
>
  <!-- svelte-ignore a11y_autofocus: a palette is for typing right away -->
  <input
    type="text"
    role="combobox"
    aria-label="Find a command"
    aria-expanded="true"
    aria-controls="commands"
    aria-activedescendant={found.length ? `command-${chosen}` : undefined}
    placeholder="Find a command"
    autocomplete="off"
    spellcheck="false"
    autofocus
    bind:value={query}
    oninput={() => (chosen = 0)}
    {onkeydown}
  >
  <div id="commands" role="listbox" aria-label="Commands">
    {#each found as command, index (index)}
      <!-- svelte-ignore a11y_click_events_have_key_events: the text field handles the keys -->
      <!-- biome-ignore lint/a11y/useKeyWithClickEvents: the text field handles the keys -->
      <div
        id="command-{index}"
        role="option"
        tabindex="-1"
        aria-selected={index === chosen}
        onclick={() => run(command)}
      >
        <span>{command.label}</span>
        <small class="quiet">{command.group}</small>
      </div>
    {/each}
  </div>
  {#if found.length === 0}
    <p class="quiet" role="status">No command has these words. Try fewer.</p>
  {/if}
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

  /* The chosen command shows where the keyboard is. */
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

  [role='option']:hover {
    background: var(--flab-quiet);
  }

  [aria-selected='true'],
  [aria-selected='true']:hover {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  p {
    padding: 8px 12px 14px;
  }
</style>
