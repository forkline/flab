<script lang="ts">
/** A small picture. It opens large if there is something to open. */
import { untrack } from 'svelte'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'

interface Props {
  name: string
  /** A `data:` address of a small one. Otherwise the whole one is read. */
  small?: string | undefined
  whole?: (() => Promise<Blob>) | undefined
  refuses(event: Event): boolean
  onOpen(): void
}

const { name, small, whole, refuses, onOpen }: Props = $props()

let read = $state('')
let isMissing = $state(false)
/** Only a press reads it again. */
let tries = $state(0)
const reads = $derived(!small && whole !== undefined)
$effect(() => {
  // `whole` is a new function each time that something else at the field changes, and what it uses to
  // read changes with each word of the engine.
  void tries
  const get = reads && untrack(() => whole)
  if (!get) return
  let address = ''
  let isOver = false
  untrack(get).then(
    (blob) => {
      if (isOver) return
      address = URL.createObjectURL(blob)
      read = address
    },
    () => {
      if (!isOver) isMissing = true
    },
  )
  return () => {
    isOver = true
    read = ''
    URL.revokeObjectURL(address)
  }
})
const address = $derived(small ?? read)
/** The same as on “Add a picture”. */
const mark = 'M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9.5h.01'
</script>

{#snippet picture()}
  {#if isMissing}
    <Icon path={mark} size={18} />
  {:else if address}
    <!-- Once it is drawn, the address isn't needed any more. The name is said beside it. -->
    <img
      src={address}
      alt=""
      onload={() => URL.revokeObjectURL(read)}
      onerror={() => (isMissing = true)}
    />
  {/if}
{/snippet}

{#if whole}
  <button
    type="button"
    class="thumb"
    aria-label="Open “{visibly(name)}” large"
    title={isMissing ? 'It couldn’t be read. Press to try again.' : 'Open it large'}
    onclick={(event) => {
      if (refuses(event)) return
      if (isMissing && reads) {
        isMissing = false
        tries += 1
      }
      onOpen()
    }}
  >
    {@render picture()}
  </button>
{:else}
  <span class="thumb">{@render picture()}</span>
{/if}

<style>
  .thumb {
    display: grid;
    grid-template: 100% / 100%;
    flex: none;
    place-items: center;
    overflow: hidden;
    width: 44px;
    height: 44px;
    min-height: 0;
    padding: 0;
    border: 1px solid var(--flab-line);
    border-radius: 7px;
    background: var(--flab-code);
    color: var(--flab-text-quiet);
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
