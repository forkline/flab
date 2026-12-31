<script lang="ts">
/** A small picture. It opens large if there is something to open. */
import { untrack } from 'svelte'
import { exactly } from '../visibly.ts'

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
const reads = $derived(!small && whole !== undefined)
$effect(() => {
  // `whole` is a new function each time that something else at the field changes.
  const get = reads && untrack(() => whole)
  if (!get) return
  let address = ''
  let isOver = false
  get().then(
    (blob) => {
      if (isOver) return
      address = URL.createObjectURL(blob)
      read = address
    },
    () => (isMissing = true),
  )
  return () => {
    isOver = true
    read = ''
    URL.revokeObjectURL(address)
  }
})
const address = $derived(small ?? read)
</script>

{#snippet picture()}
  {#if address && !isMissing}
    <!-- Once it is drawn, the address isn't needed any more. The name is said beside it. -->
    <img
      src={address}
      alt=""
      onload={() => URL.revokeObjectURL(read)}
      onerror={() => (isMissing = true)}
    />
  {/if}
{/snippet}

{#if whole && !isMissing}
  <button
    type="button"
    class="thumb"
    aria-label="Open “{exactly(name)}” large"
    title="Open it large"
    onclick={(event) => {
      if (!refuses(event)) onOpen()
    }}
  >
    {@render picture()}
  </button>
{:else}
  <span class="thumb">{@render picture()}</span>
{/if}

<style>
  .thumb {
    display: block;
    flex: none;
    overflow: hidden;
    width: 44px;
    height: 44px;
    min-height: 0;
    padding: 0;
    border: 1px solid var(--flab-line);
    border-radius: 7px;
    background: var(--flab-code);
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
