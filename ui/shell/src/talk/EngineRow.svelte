<script lang="ts">
/**
 * An engine in the popup, in one line: its name, and what is wrong with it. One press further are the
 * whole reason, its version and what it can't do.
 */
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
/** The one thing about it that a line has room for. The whole of it is a press away. */
const problem = $derived(
  engine.missing !== undefined
    ? 'Not installed'
    : engine.signIn !== undefined
      ? 'Not signed in'
      : undefined,
)
const more = $derived(
  engine.denied.length > 0
    ? `What ${visibly(engine.title)} can’t do`
    : engine.says || problem
      ? `More about ${visibly(engine.title)}`
      : undefined,
)
</script>

<div class={['engine', isChosen && 'on']}>
  <div class="line">
    {@render children()}
    {#if more}
      <button
        type="button"
        class={['small', problem && 'wrong']}
        title={more}
        aria-label={[problem, more].filter(Boolean).join(': ')}
        aria-expanded={open}
        aria-controls={open ? `${id}-more` : undefined}
        onclick={() => {
          open = !open
        }}
      >
        {problem ?? ''}<span class="arrow" aria-hidden="true"></span>
      </button>
    {/if}
  </div>
  <!-- A screen reader hears it with the name of the engine, also while it isn’t shown. -->
  {#if engine.missing !== undefined}
    <p id="{id}-why" class={['small', !open && 'words']}>
      Flab can’t find its program <code>{visibly(engine.missing)}</code> on this computer.
    </p>
  {:else if engine.signIn !== undefined}
    <p id="{id}-why" class={['small', !open && 'words']}>
      {typeof engine.says === 'object' ? signInOf(engine.says) : 'Nobody is signed in.'} Run <code>{visibly(engine.signIn)}</code> in a terminal, and sign in there.
    </p>
  {/if}
  {#if open}
    <div id="{id}-more">
      {#if engine.says}<div class="says"><EngineSays says={engine.says} /></div>{/if}
      {#if engine.denied.length > 0}
        <p class="small">What it can’t do:</p>
        <ul class="small">
          {#each engine.denied as { what, why } (what)}
            <li>{what}{#if why}<span class="quiet">: {visibly(why)}</span>{/if}</li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</div>

<style>
  .engine {
    /* What is hidden from the eye in it is placed within it. */
    position: relative;
    min-width: 0;
    border-radius: var(--flab-shape-item);
    overflow-wrap: anywhere;
  }

  .on {
    background: var(--flab-selected-fill);
  }

  .line {
    display: flex;
    align-items: center;
    min-height: 34px;
  }

  button {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 12px;
    background: none;
    color: var(--flab-text-quiet);
    font-weight: 500;
  }

  @media (pointer: coarse), (width < 760px) {
    .line,
    button {
      min-height: 44px;
    }
  }

  button:hover {
    background: none;
    box-shadow: none;
    color: var(--flab-text);
    text-decoration: underline;
  }

  .wrong {
    color: var(--flab-attention-text);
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

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    padding: 0;
    clip-path: inset(50%);
  }

  .on .quiet {
    color: inherit;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
