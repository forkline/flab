<script lang="ts">
/** A full path, with the folders that begin like what is typed. A page can't open a folder dialog. */
import type { Ready } from './ready.ts'

interface Props {
  ready: Ready
  id: string
  label: string
  value: string
}

let { ready, id, label, value = $bindable() }: Props = $props()

let folders = $state.raw<string[]>([])
let asked = 0

async function suggest() {
  const mine = ++asked
  const found = await ready.folders(value).catch(() => [])
  // Only the answer to what is in the field now.
  if (mine === asked) folders = found
}
</script>

<label class="field" for={id}>{label}</label>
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
<datalist id="{id}-folders">
  {#each folders as folder (folder)}
    <option value={folder}></option>
  {/each}
</datalist>

<style>
  label {
    font-weight: 600;
  }

  .path {
    width: 100%;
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
