<script lang="ts">
/** Opens the chooser of the computer or the phone for pictures and files. */
import Icon from '../Icon.svelte'
import type { FieldPictures } from './field-pictures.svelte.ts'

interface Props {
  id: string
  pictures: FieldPictures
  /** Why the engine takes no pictures, if it says so. Files go to every engine. */
  denied: string | undefined
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
}

const { id, pictures, denied, refuses }: Props = $props()

let input = $state<HTMLInputElement>()
const what = $derived(denied === undefined ? 'Add a picture or a file' : 'Add a file')

function choose(event: Event & { currentTarget: HTMLInputElement }) {
  pictures.add([...(event.currentTarget.files ?? [])])
  // The same one can be chosen again.
  event.currentTarget.value = ''
}
</script>

<button
  type="button"
  class="add-picture"
  aria-label={what}
  title="{what}. You can also paste one, or drop it here.{denied === undefined ? '' : ` ${denied}`}"
  aria-describedby={denied === undefined ? undefined : `${id}-why`}
  onclick={(event) => {
    if (!refuses(event)) input?.click()
  }}
>
  <Icon
    path="M20 11.5l-8.2 8.2a5 5 0 0 1-7.1-7.1l8.6-8.6a3.4 3.4 0 0 1 4.8 4.8l-8.5 8.5a1.7 1.7 0 0 1-2.4-2.4l7.8-7.8"
    size={18}
  />
</button>
{#if denied !== undefined}
  <span id="{id}-why" class="words">{denied}</span>
{/if}
<input
  bind:this={input}
  type="file"
  multiple
  hidden
  aria-label="Pictures and files"
  onchange={choose}
/>

<style>
  .add-picture {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    min-height: 32px;
    margin-left: -8px;
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
  }

  .add-picture:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  @media (pointer: coarse), (width < 760px) {
    .add-picture {
      width: 44px;
      min-height: 44px;
    }
  }
</style>
