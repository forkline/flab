<script lang="ts">
/** An engine in the popup: why it can't be used, and one press further what it can't do. */
import type { Snippet } from 'svelte'
import { visibly } from '../visibly.ts'
import EngineSays from './EngineSays.svelte'
import type { EngineShown } from './engines.ts'
import { signInOf } from './says.ts'

interface Props {
  /** For the ids of elements. `{id}-why` is the reason. */
  id: string
  engine: EngineShown
  isChosen?: boolean
  /** Its name, or what chooses it. */
  children: Snippet
}

const { id, engine, isChosen = false, children }: Props = $props()

let open = $state(false)
</script>

<div class={['engine', isChosen && 'on']}>
  <div class="line">
    {@render children()}
    {#if engine.denied.length > 0}
      <button
        type="button"
        class="small"
        aria-label="What {visibly(engine.title)} can’t do"
        aria-expanded={open}
        aria-controls={open ? `${id}-denied` : undefined}
        onclick={() => {
          open = !open
        }}
      >
        What it can’t do <span class="arrow" aria-hidden="true"></span>
      </button>
    {/if}
  </div>
  {#if engine.missing !== undefined}
    <p id="{id}-why" class="small">
      Flab can’t find its program <code>{visibly(engine.missing)}</code> on this computer.
    </p>
  {:else if engine.signIn !== undefined}
    <p id="{id}-why" class="small">
      {typeof engine.says === 'object' ? signInOf(engine.says) : 'Nobody is signed in.'} Run <code>{visibly(engine.signIn)}</code> in a terminal, and sign in there.
    </p>
  {/if}
  {#if engine.says}<div class="says"><EngineSays says={engine.says} /></div>{/if}
  {#if open && engine.denied.length > 0}
    <ul id="{id}-denied" class="small">
      {#each engine.denied as { what, why } (what)}
        <li>{what}{#if why}<span class="quiet">: {visibly(why)}</span>{/if}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .engine {
    min-width: 0;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    overflow-wrap: anywhere;
  }

  .on {
    border-color: var(--flab-selected-text);
    background: var(--flab-selected-fill);
  }

  .line {
    display: flex;
    align-items: center;
    min-height: 40px;
  }

  @media (pointer: coarse) {
    .line,
    button {
      min-height: 44px;
    }
  }

  button {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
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

  .says,
  p,
  ul {
    margin: 0;
    padding: 0 12px 10px;
  }

  ul {
    display: grid;
    gap: 4px;
    padding-left: 28px;
    list-style: disc;
  }

  .on .quiet {
    color: inherit;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
