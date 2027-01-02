<script lang="ts">
/**
 * The heading of a new conversation, above its field: “What should be done in shop?” The product in
 * it is the button that chooses another.
 */
import type { Product } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'
import Popped from './Popped.svelte'
import { FLAB } from './set-up.ts'
import type { Wish } from './wish.svelte.ts'

interface Props {
  id: string
  wish: Wish
  products: Product[]
  product: string
  closeOn: string
  refuses(event: Event): boolean
  onProduct(name: string): void
  onLook(): void
}

const {
  id,
  wish,
  products,
  product,
  closeOn,
  refuses,
  onProduct,
  onLook,
}: Props = $props()

const inFlab = $derived(wish.chosen === FLAB)
const repositories = $derived(wish.repositories(product))
const subjects = $derived([
  ...products.map(({ name }) => ({ value: name, title: visibly(name), about: '' })),
  { value: '', title: 'No product', about: '' },
  {
    value: FLAB,
    title: 'Your Flab repository',
    about: 'Factories, products and connections',
  },
])
const chosen = $derived(inFlab ? FLAB : product)
const subject = $derived(subjects.find(({ value }) => value === chosen))
/** About nothing, there is nothing that it would be done in. */
const isIn = $derived(chosen !== '' && subject !== undefined)
const name = $derived(inFlab ? 'your Flab repository' : (subject?.title ?? 'No product'))
</script>

<div class="asks-what">
  <h3>
    {#if isIn}What should be done in <span class="words">{name}?</span>{:else}What should be done?{/if}
  </h3>
  <Popped id="{id}-about" label="What it is about" about="About" chooses look="heading" width={360} {closeOn} {refuses}>
    {#snippet words()}
      <span>{name}</span>
    {/snippet}
    {#snippet children(close)}
      <fieldset>
        <legend>What it is about</legend>
        {#each subjects as { value, title, about } (value)}
          <label class="pop-row">
            <span>{title}{#if about}<small>{about}</small>{/if}</span>
            <input
              type="radio"
              name="{id}-product"
              checked={value === chosen}
              onchange={() => onProduct(value)}
              onclick={(event) => {
                // An arrow key goes through them, and only a press has chosen. Once the list is
                // closed, the browser no longer says that the choice changed.
                if (event.detail === 0) return
                onProduct(value)
                close()
              }}
            >
          </label>
        {/each}
      </fieldset>
      {#if repositories.length > 1 && !inFlab}
        <fieldset>
          <legend>Repository</legend>
          {#each repositories as name (name)}
            <label class="pop-row">
              <span>{visibly(name)}</span>
              <input
                type="radio"
                name="{id}-repository"
                checked={wish.isRepository(name)}
                onchange={() => void wish.look(product, name)}
              >
            </label>
          {/each}
        </fieldset>
      {/if}
      <hr>
      <button
        type="button"
        class="pop-row"
        onclick={() => {
          close()
          onLook()
        }}
      >
        <span>
          Look at this repository with me
          <small>Writes a first message, for you to read and send</small>
        </span>
      </button>
    {/snippet}
  </Popped>
  {#if isIn}<span class="mark" aria-hidden="true">?</span>{/if}
</div>

<style>
  .asks-what {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: center;
    min-width: 0;
    padding: 0 0 10px;
    font-size: 24px;
    font-weight: 500;
    line-height: 1.3;
  }

  h3 {
    margin: 0 7px 0 0;
    font: inherit;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .mark {
    margin-left: -2px;
  }

  .pop-row > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  @media (width < 760px) {
    .asks-what {
      font-size: 21px;
    }
  }
</style>
