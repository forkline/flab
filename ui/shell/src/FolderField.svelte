<script lang="ts">
/**
 * A full path, with the folders that begin like what is typed. A page can't open a folder dialog,
 * but Flab can have one open on the computer that it runs on. It only fills in the field.
 */
import { onDestroy, tick } from 'svelte'
import type { Ready } from './ready.ts'
import { visibly } from './visibly.ts'

interface Props {
  ready: Ready
  id: string
  label: string
  value: string
  /** A folder dialog can open. */
  choose: boolean
}

let { ready, id, label, value = $bindable(), choose }: Props = $props()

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
let stopper = $state<HTMLButtonElement>()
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
  const here = [document.body, button, stopper].includes(document.activeElement as HTMLElement)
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
  <label class="field" for={id}>{label}</label>
  <div class="with-button">
    <input
      {id}
      class="path"
      list="{id}-folders"
      autocomplete="off"
      spellcheck="false"
      bind:value
      onfocus={suggest}
      oninput={suggest}
    >
    {#if choose}
      <button
        bind:this={button}
        type="button"
        aria-label="Choose… {label}"
        aria-disabled={open !== undefined}
        onclick={chooseFolder}
      >
        Choose…
      </button>
    {/if}
  </div>
  <div role="status">
    {#if open}
      <p class="note">
        A folder dialog is open on the computer that runs Flab. It can be behind this window.
      </p>
    {/if}
  </div>
  {#if open}
    <button bind:this={stopper} type="button" onclick={() => open?.abort()}>Stop waiting</button>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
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
    justify-items: start;
    justify-self: stretch;
    gap: 10px;
  }

  label {
    font-weight: 600;
  }

  /* The status is there before it says something, and takes no room until then. */
  [role="status"]:empty {
    margin-top: -10px;
  }

  .with-button {
    display: flex;
    gap: 8px;
    width: 100%;
  }

  .with-button button {
    flex: none;
  }

  .path {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
