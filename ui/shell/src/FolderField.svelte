<script lang="ts">
/**
 * A full path, with the folders that begin like what is typed. A page can't open a folder dialog,
 * but Flab can have one open on the computer that it runs on. It only fills in the field.
 */
import { onDestroy, type Snippet, tick } from 'svelte'
import type { Ready } from './ready.ts'
import { visibly } from './visibly.ts'

interface Props {
  ready: Ready
  id: string
  label: string
  value: string
  /** A folder dialog can open. */
  choose: boolean
  /** One line of help. */
  children: Snippet
}

let { ready, id, label, value = $bindable(), choose, children }: Props = $props()

const waiting = 'The dialog is open where Flab runs, maybe behind this window.'

let folders = $state.raw<string[]>([])
let asked = 0

async function suggest() {
  const mine = ++asked
  const found = await ready.folders(value).catch(() => [])
  // Only the answer to what is in the field now.
  if (mine === asked) folders = found
}

let whole: HTMLDivElement
let button = $state<HTMLButtonElement>()
/** While a dialog is open. */
let open = $state.raw<AbortController>()
let problem = $state('')

async function chooseFolder() {
  if (open) return
  const mine = new AbortController()
  open = mine
  problem = ''
  let chosen: string | null = null
  try {
    chosen = await ready.chooseFolder(value, mine.signal)
  } catch (error) {
    if (!mine.signal.aborted) problem = String(error)
  }
  // Not if the person has moved on to something else meanwhile.
  const here = [document.body, button].includes(document.activeElement as HTMLElement)
  open = undefined
  if (chosen !== null && !mine.signal.aborted) {
    value = chosen
    // What was shown for another folder goes, as when somebody types.
    whole.dispatchEvent(new Event('input', { bubbles: true }))
  }
  await tick()
  // Not to the field: WebKitGTK would open its list of suggestions over what comes next.
  if (here) button?.focus()
}

onDestroy(() => open?.abort())
</script>

<div class="folder" bind:this={whole}>
  <label for={id}>{label}</label>
  <div class="with-button">
    <input
      {id}
      class="path"
      list="{id}-folders"
      autocomplete="off"
      spellcheck="false"
      aria-describedby="{id}-help"
      bind:value
      onfocus={suggest}
      oninput={suggest}
    >
    {#if choose}
      <!-- One button for both, so that nothing moves and the keyboard stays where it is. -->
      <button
        bind:this={button}
        type="button"
        aria-label={open ? undefined : `Choose… ${label}`}
        onclick={() => (open ? open.abort() : void chooseFolder())}
      >
        {open ? 'Stop waiting' : 'Choose…'}
      </button>
    {/if}
  </div>
  {#if problem}<p class="wrong small" role="alert">{visibly(problem)}</p>{/if}
  <!-- What is said while a dialog is open takes the place of the help. -->
  <div class="below small quiet">
    <p id="{id}-help" class={['help', open && 'away']}>{@render children()}</p>
    <p role="status">{#if open}{waiting}{/if}</p>
    <!-- Its room is there before, so that nothing moves when it takes more lines than the help. -->
    {#if choose}<p class="away" aria-hidden="true">{waiting}</p>{/if}
  </div>
</div>
<datalist id="{id}-folders">
  {#each folders as folder (folder)}
    <option value={folder}></option>
  {/each}
</datalist>

<style>
  .folder {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  label {
    font-weight: 600;
  }

  .with-button {
    display: flex;
    gap: 8px;
  }

  /* As wide with either of its words. */
  .with-button button {
    flex: none;
    min-width: 124px;
  }

  .path {
    flex: 1;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .wrong {
    color: var(--flab-bad-text);
    font-weight: 600;
  }

  .below {
    display: grid;
  }

  .below > p {
    grid-area: 1 / 1;
  }

  /* It lies over the help, which can be selected while there is nothing to say. */
  .below > [role="status"] {
    pointer-events: none;
  }

  .away {
    visibility: hidden;
  }
</style>
