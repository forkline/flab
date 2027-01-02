<script lang="ts">
/** Opens the chooser of the computer or the phone for pictures. */
import Icon from '../Icon.svelte'
import type { FieldPictures } from './field-pictures.svelte.ts'

interface Props {
  id: string
  pictures: FieldPictures
  /** Why the engine takes none, if it says so. */
  denied: string | undefined
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
}

const { id, pictures, denied, refuses }: Props = $props()

let input = $state<HTMLInputElement>()
/** So that a press on the button says something too, where nobody can point at it. */
let isSaid = $state(false)
$effect(() => {
  if (denied === undefined) isSaid = false
})

function press(event: MouseEvent) {
  if (refuses(event)) return
  if (denied === undefined) input?.click()
  else isSaid = !isSaid
}

function choose(event: Event & { currentTarget: HTMLInputElement }) {
  pictures.add([...(event.currentTarget.files ?? [])])
  // The same one can be chosen again.
  event.currentTarget.value = ''
}
</script>

<button
  type="button"
  class="add-picture"
  aria-label="Add a picture"
  title={denied ?? 'Add a picture. You can also paste one, or drop it here.'}
  aria-disabled={denied !== undefined}
  aria-describedby={denied === undefined ? undefined : `${id}-why`}
  onclick={press}
>
  <Icon path="M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9.5h.01" size={18} />
</button>
{#if denied !== undefined}
  <span id="{id}-why" class={['why', !isSaid && 'words']} role="status">{denied}</span>
{/if}
<input
  bind:this={input}
  type="file"
  accept="image/*"
  multiple
  hidden
  aria-label="Pictures"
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

  .add-picture[aria-disabled='true'] {
    opacity: 0.6;
  }

  .why {
    flex: 0 1 auto;
    min-width: 0;
    font-size: 12.5px;
    overflow-wrap: anywhere;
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

  /* There the row could take it to a line of its own. */
  @media (width < 760px) {
    .why {
      flex: 1 1 0;
    }
  }
</style>
