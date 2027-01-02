<script lang="ts">
import { tick } from 'svelte'
import { modal } from './hands.ts'
import { isSameAddress, partsOf, type Repository } from './where.ts'

interface Props {
  /** Whether all of it can be chosen. Not on Today, which is about everything. */
  isWide: boolean
  /** The products to choose from. Empty while there aren't several. */
  products: string[]
  repositories: Repository[]
  /** The product that is chosen, or empty. */
  product: string
  /** The repository that is chosen, or empty. */
  repository: string
  onProduct(name: string): void
  onRepository(address: string): void
}

const { isWide, products, repositories, product, repository, onProduct, onRepository }: Props = $props()

/** From this many on, one searches and doesn't look. */
const many = 10

let isOpen = $state(false)
let words = $state('')
let list = $state<HTMLElement>()

const chosen = $derived(repository ? partsOf(repository) : undefined)
/** Two of the same path on two hosts are told apart. */
const isTwice = $derived(
  chosen !== undefined &&
    repositories.filter((one) => isSameAddress(partsOf(one.repository).path, chosen.path)).length > 1,
)
const label = $derived(
  chosen
    ? `${isTwice ? `${chosen.host}/` : ''}${chosen.path}`
    : product || (isWide ? 'Everything' : 'Repositories'),
)

const has = (text: string) => text.toLowerCase().includes(words.trim().toLowerCase())
const foundProducts = $derived(products.filter(has))
const found = $derived(repositories.filter((one) => has(one.repository)))

function open() {
  words = ''
  isOpen = true
}

function choose(then: () => void) {
  isOpen = false
  then()
}

const choices = () => [...(list?.querySelectorAll('button') ?? [])]

/** The arrows go through the choices, and from the first one back to the field. */
async function onkeydown(event: KeyboardEvent & { currentTarget: HTMLDialogElement }) {
  const field = event.currentTarget.querySelector('input')
  if (event.key === 'Enter' && event.target === field) {
    event.preventDefault()
    choices()[0]?.click()
    return
  }
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (!step) return
  event.preventDefault()
  await tick()
  const all = choices()
  const at = all.indexOf(document.activeElement as HTMLButtonElement)
  if (at === 0 && step < 0 && field) return field.focus()
  all[at < 0 ? 0 : Math.min(all.length - 1, Math.max(0, at + step))]?.focus()
}
</script>

<button type="button" class="where" aria-haspopup="dialog" onclick={open}>
  {#if chosen || isWide}
    <span class="quiet">Show</span>
  {/if}
  <span class="value">{label}</span>
</button>

{#if isOpen}
  <dialog
    {@attach (element) => {
      const back = modal(element)
      const to = element.querySelector<HTMLElement>('input, [aria-current="true"], button')
      to?.focus()
      return back
    }}
    aria-labelledby="where-title"
    closedby="any"
    {onkeydown}
    onclose={() => (isOpen = false)}
  >
    <h2 id="where-title" class="panel-title">What to look at</h2>
    {#if products.length + repositories.length >= many}
      <input type="search" aria-label="Search" placeholder="Search" bind:value={words} />
    {/if}
    <div class="choices" bind:this={list}>
      {#if isWide}
        <section aria-label="Products">
          {#if products.length}
            <h3 class="small quiet">Products</h3>
          {/if}
          {#if !words.trim()}
            <button
              type="button"
              aria-current={!product && !repository}
              onclick={() => choose(() => onProduct(''))}
            >
              Everything
            </button>
          {/if}
          {#each foundProducts as name (name)}
            <button
              type="button"
              aria-current={!repository && product === name}
              onclick={() => choose(() => onProduct(name))}
            >
              {name}
            </button>
          {/each}
        </section>
      {/if}
      {#if found.length}
        <section aria-label="Repositories">
          <h3 class="small quiet">Repositories</h3>
          {#each found as one (one.repository)}
            {const { host, path } = $derived(partsOf(one.repository))}
            <button
              type="button"
              aria-current={isSameAddress(one.repository, repository)}
              onclick={() => choose(() => onRepository(one.repository))}
            >
              <span>{path}</span>
              <span class="small quiet host">{host}</span>
            </button>
          {/each}
        </section>
      {/if}
    </div>
    <p class="small quiet" role="status">
      {words.trim() && !found.length && !foundProducts.length ? 'Nothing has these words.' : ''}
    </p>
  </dialog>
{/if}

<style>
  .where {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: min(360px, 100%);
  }

  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: min(480px, calc(100vw - 24px));
    max-height: min(640px, calc(100dvh - 24px));
  }

  input {
    height: 44px;
    flex: none;
    padding: 0 12px;
    border: 1px solid var(--flab-line);
    border-radius: 8px;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 16px;
  }

  input::placeholder {
    color: var(--flab-text-quiet);
    opacity: 1;
  }

  .choices {
    flex: 1;
    min-height: 0;
    padding: 4px;
    overflow-y: auto;
  }

  section {
    display: grid;
    gap: 4px;
  }

  h3 {
    margin: 8px 0 2px;
  }

  section button {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 2px 12px;
    text-align: start;
    overflow-wrap: anywhere;
  }

  button[aria-current='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  button[aria-current='true'] .host {
    color: inherit;
  }
</style>
