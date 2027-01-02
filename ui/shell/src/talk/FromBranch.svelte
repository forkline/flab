<script lang="ts">
/** The branch that a new private copy starts from, beside the line that says where it works. */
import { visibly } from '../visibly.ts'
import Popped from './Popped.svelte'
import type { Wish } from './wish.svelte.ts'

interface Props {
  id: string
  wish: Wish
  product: string
  closeOn: string
  refuses(event: Event): boolean
}

const { id, wish, product, closeOn, refuses }: Props = $props()

const where = $derived(wish.at(product))
const chosen = $derived(wish.from(product))
const usual = $derived(where?.branch)
const others = $derived((where?.branches ?? []).filter(({ name }) => name !== usual))
const remote = $derived(others.find(({ name }) => name === chosen?.name)?.remote === true)
const folder = 'the commit of your folder'
</script>

{#if others.length > 0}
  <Popped
    id="{id}-from"
    label="The branch it starts from"
    about="The branch it starts from"
    chooses
    look="line"
    {closeOn}
    {refuses}
  >
    {#snippet words()}
      <span>
        from {chosen ? visibly(chosen.name) : usual ? visibly(usual) : folder}{remote
          ? ', only on the remote'
          : ''}
      </span>
    {/snippet}
    {#snippet children()}
      <fieldset>
        <legend>The branch it starts from</legend>
        <label class="pop-row">
          <span>
            {usual ? visibly(usual) : 'No branch'}
            <small>As your folder has it now</small>
          </span>
          <input
            type="radio"
            name="{id}-from"
            checked={!chosen}
            onchange={() => wish.startFrom(product, undefined)}
          >
        </label>
        {#each others as branch (branch.name)}
          <label class="pop-row">
            <span>
              {visibly(branch.name)}
              {#if branch.remote}<small>Only on the remote, as it was last fetched</small>{/if}
            </span>
            <input
              type="radio"
              name="{id}-from"
              checked={chosen?.name === branch.name}
              onchange={() => wish.startFrom(product, branch)}
            >
          </label>
        {/each}
      </fieldset>
    {/snippet}
  </Popped>
{/if}

<style>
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
</style>
