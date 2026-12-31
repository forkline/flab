<script lang="ts">
/** One picture, as large as the window allows. `Esc` closes it. */
import { exactly, visibly } from '../visibly.ts'

interface Props {
  id: string
  name: string
  whole: () => Promise<Blob>
  onClose(): void
}

const { id, name, whole, onClose }: Props = $props()

let dialog = $state<HTMLDialogElement>()
let address = $state('')
let why = $state('')
$effect(() => {
  let made = ''
  let isOver = false
  whole().then(
    (blob) => {
      if (isOver) return
      made = URL.createObjectURL(blob)
      address = made
    },
    (error) => (why = visibly(String(error?.message ?? error))),
  )
  return () => {
    isOver = true
    URL.revokeObjectURL(made)
  }
})
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => element.showModal()}
  aria-labelledby="{id}-title"
  onclose={onClose}
>
  <header>
    <h2 id="{id}-title" class="panel-title">{exactly(name)}</h2>
    <button type="button" onclick={() => dialog?.close()}>Close</button>
  </header>
  {#if why}
    <p role="alert">It can’t be shown: {why}</p>
  {:else if address}
    <img src={address} alt={exactly(name)} onerror={() => (why = 'this browser can’t read it.')} />
  {:else}
    <p role="status">Loading…</p>
  {/if}
</dialog>

<style>
  dialog {
    width: max-content;
    max-width: calc(100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 14px;
    overflow: auto;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 10px;
  }

  h2 {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  header button {
    flex: none;
  }

  img {
    display: block;
    max-width: 100%;
    max-height: calc(100dvh - 120px);
    margin: auto;
    border-radius: 6px;
    object-fit: contain;
  }

  @media (pointer: coarse) {
    header button {
      min-height: 44px;
    }
  }
</style>
