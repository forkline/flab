<script lang="ts">
/** How much effort the model takes, in the list of the models. Only the levels that it has. */
import type { Effort } from '../ready.ts'
import { nameOfEffort } from './effort.ts'

interface Props {
  efforts: Effort[]
  /** The one that counts, if that is known. */
  value: string | undefined
  /** The one that the model takes by itself. */
  usual: string | undefined
  onChoose(event: MouseEvent, effort: string): void
}

const { efforts, value, usual, onChoose }: Props = $props()
</script>

<fieldset>
  <legend class="words">Effort</legend>
  <p class="small quiet" aria-hidden="true">Effort</p>
  <div class="levels">
    {#each efforts as one (one.value)}
      <button
        type="button"
        aria-pressed={one.value === value}
        title={one.value === usual ? 'What the model takes by itself' : undefined}
        onclick={(event) => onChoose(event, one.value)}
      >
        {nameOfEffort(one)}{#if one.value === usual}<span class="words">, its usual</span>{/if}
      </button>
    {/each}
  </div>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 10px;
    min-width: 0;
    margin: 0;
    padding: 0 12px;
    border: 0;
  }

  p {
    margin: 0;
    font-weight: 600;
  }

  .levels {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    margin-left: -2px;
  }

  button {
    position: relative;
    min-height: 32px;
    padding: 0 9px;
    border-radius: var(--flab-shape-item);
    background: none;
    color: var(--flab-text);
    font-size: 13px;
    font-weight: 500;
  }

  button:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      min-height: 44px;
    }
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }
</style>
