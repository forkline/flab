<script lang="ts">
/** Shows and hides the terminal of a conversation, in the bar above it. */
import Icon from '../Icon.svelte'
import { chosenKeys } from '../keys.svelte.ts'
import { shortcut } from '../keys.ts'
import type { Terminals } from './terminals.svelte.ts'

const { terminals }: { terminals: Terminals } = $props()

const count = $derived(terminals.list.length)
/** Shells that go on out of sight. */
const hidden = $derived(terminals.isOpen ? 0 : count)
const keys = $derived(chosenKeys.of('terminal'))
const title = $derived(`${terminals.isOpen ? 'Hide' : 'Show'} the terminal (${keys})`)
</script>

<button
  class="your-terminal"
  data-terminal
  aria-label={hidden > 0 ? `Terminal, ${hidden} open` : 'Terminal'}
  aria-pressed={terminals.isOpen}
  aria-keyshortcuts={shortcut(keys)}
  {title}
  onclick={() => terminals.toggle()}
>
  <Icon path="M4 5h16v14H4zM4 14.5h16" size={17} />
  {#if hidden > 0}<span class="dot"></span>{/if}
</button>

<style>
  button {
    position: relative;
    display: grid;
    flex: none;
    order: 2;
    place-items: center;
    width: 36px;
    min-height: 32px;
    margin-left: auto;
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
  }

  button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .dot {
    position: absolute;
    top: calc(50% - 11px);
    left: calc(50% + 5px);
    width: 7px;
    height: 7px;
    border: 1px solid var(--flab-panel);
    border-radius: 999px;
    background: var(--flab-measure);
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      width: 44px;
      min-height: 44px;
    }
  }
</style>
