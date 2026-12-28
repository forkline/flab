<script lang="ts">
/** What to do, as the core or a connector says it: a command can be copied, an address opened. */
import { visibly } from '../visibly.ts'
import { partsOf } from './told.ts'

const { text }: { text: string } = $props()

const parts = $derived(partsOf(text))
let said = $state<{ command: string; words: string }>()

async function copy(command: string) {
  try {
    await navigator.clipboard.writeText(command)
    said = { command, words: 'Copied' }
  } catch {
    said = { command, words: 'Select it, and copy it' }
  }
}
</script>

<div class="told">
  {#each parts as { is, text } (`${is} ${text}`)}
    {#if is === 'words'}<span>{visibly(text)}</span>
    {:else if is === 'link'}<a href={text} target="_blank" rel="noopener noreferrer">{visibly(text.slice('https://'.length))}</a>
    {:else}
      <span class="command">
        <code>{visibly(text)}</code>
        <button type="button" aria-label="Copy {text}" onclick={() => void copy(text)}>
          {said?.command === text ? said.words : 'Copy'}
        </button>
      </span>
    {/if}
  {/each}
  <span class="unseen" role="status">{said?.words ?? ''}</span>
</div>

<style>
  .told {
    position: relative;
    max-width: var(--flab-reading-width);
    overflow-wrap: anywhere;
  }

  .command {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: fit-content;
    max-width: 100%;
    margin: 8px 0;
    padding: 0 0 0 14px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    color: var(--flab-text);
  }

  code {
    min-width: 0;
  }

  .command button {
    flex: none;
    border-radius: 0 var(--flab-shape-item) var(--flab-shape-item) 0;
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }
</style>
