<script lang="ts">
/** The commands that Flab runs on each change of a product: each a name and a command. */
import { type Snippet, tick } from 'svelte'
import type { Check } from '../ready.ts'

interface Props {
  /** The beginning of the ids. */
  id: string
  checks: (Check & { key: number })[]
  /** One was added or taken away, which no field says. */
  onEdited(): void
  /** More ways to get one. */
  children?: Snippet
}

let { id, checks = $bindable(), onEdited, children }: Props = $props()

let next = 0

async function add() {
  onEdited()
  const key = --next
  checks.push({ name: '', command: '', key })
  await tick()
  document.getElementById(`${id}-name-${key}`)?.focus()
}

/** The keyboard goes on at the row that took its place, or else at the one before. */
async function remove(at: number) {
  onEdited()
  checks.splice(at, 1)
  const next = checks[at] ?? checks[at - 1]
  await tick()
  document.getElementById(next ? `${id}-name-${next.key}` : `${id}-add`)?.focus()
}
</script>

<fieldset>
  <legend>Checks</legend>
  <p class="help small quiet">Commands that have to pass on each change, in a fresh clone.</p>
  {#each checks as check, at (check.key)}
    <div class="check">
      <input
        id="{id}-name-{check.key}"
        class="name"
        aria-label="Name of check {at + 1}"
        placeholder="test"
        spellcheck="false"
        autocapitalize="off"
        bind:value={check.name}
      >
      <input
        class="command"
        aria-label="Command of {check.name || `check ${at + 1}`}"
        placeholder="just test"
        spellcheck="false"
        autocapitalize="off"
        bind:value={check.command}
      >
      <button type="button" aria-label="Remove {check.name || `check ${at + 1}`}" onclick={() => void remove(at)}>
        Remove
      </button>
    </div>
  {/each}
  <div class="buttons">
    <button id="{id}-add" type="button" onclick={() => void add()}>Add a check</button>
    {@render children?.()}
  </div>
</fieldset>

<style>
  .check {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) auto;
    gap: 8px;
  }

  .command {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  @media (width < 560px) {
    .check {
      grid-template-columns: minmax(0, 1fr) auto;
      padding-bottom: 8px;
    }

    .command {
      grid-row: 2;
      grid-column: 1 / -1;
    }
  }
</style>
