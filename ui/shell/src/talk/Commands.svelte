<script lang="ts">
/** What an engine’s commands do, one press further in the popup, in the engine’s own words. */
import { tick } from 'svelte'
import { visibly } from '../visibly.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** How the engine is called. */
  engine: string
  /** Without the `/`. */
  names: string[]
  descriptions: Record<string, string> | undefined
}

const { id, engine, names, descriptions = {} }: Props = $props()

let root: HTMLElement
let open = $state(false)

/** A name can be any word, also one that every object has. */
const says = (name: string) =>
  Object.hasOwn(descriptions, name) ? descriptions[name]?.trim() : undefined

async function toggle() {
  open = !open
  if (!open) return
  await tick()
  // It is the last thing in the popup, so what opened would be below its edge.
  root.scrollIntoView({ block: 'start' })
}
</script>

<div class="commands small" bind:this={root}>
  <button
    type="button"
    class="small"
    aria-expanded={open}
    aria-controls={open ? id : undefined}
    onclick={toggle}
  >
    What its commands do <span class="arrow" aria-hidden="true"></span>
  </button>
  {#if open}
    <div {id}>
      <p>
        A message can begin with one of these. The words are from {visibly(engine)} or from the
        repository, not from Flab.
      </p>
      <ul>
        {#each names as name, index (index)}
          {const what = $derived(says(name))}
          <li>
            <code>/{visibly(name)}</code>
            <span class="quiet">{what ? visibly(what) : 'It doesn’t say what this does.'}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .commands {
    min-width: 0;
    border-top: 1px solid var(--flab-line);
    overflow-wrap: anywhere;
  }

  button {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 34px;
    padding: 0 10px;
    background: none;
    color: var(--flab-text-quiet);
    font-weight: 500;
  }

  button:hover {
    background: none;
    box-shadow: none;
    color: var(--flab-text);
    text-decoration: underline;
  }

  @media (pointer: coarse) {
    button {
      min-height: 44px;
    }
  }

  .arrow {
    width: 5px;
    height: 5px;
    margin-top: -3px;
    border: solid currentColor;
    border-width: 0 1.6px 1.6px 0;
    rotate: 45deg;
  }

  [aria-expanded='true'] .arrow {
    margin-top: 3px;
    rotate: 225deg;
  }

  p,
  ul {
    margin: 0;
    padding: 0 10px 8px;
  }

  /* Whose words these are stays in view, over the padding of the popup too. */
  p {
    position: sticky;
    top: -8px;
    padding-top: 8px;
    background: var(--flab-panel);
  }

  ul {
    display: grid;
    gap: 8px;
    list-style: none;
  }

  li {
    display: grid;
    gap: 2px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
