<!-- One line or file that looks private. Only the person says that they looked at it. -->
<script lang="ts">
import type { Place, SharedFile } from './share.ts'
import { type Found, linesAround } from './shared-places.ts'
import { visibly } from './visibly.ts'

interface Props {
  place: Found
  file: SharedFile | undefined
  all: Place[]
  looked: boolean
  onLooked(looked: boolean): void
}

const { place, file, all, looked, onLooked }: Props = $props()

const listed = new Intl.ListFormat('en')

let isShown = $state(false)
const lines = $derived(linesAround(file, place, all))
const isHidden = $derived(lines.some((line) => line.parts.some((part) => part.hidden)))
const why = $derived(listed.format(place.whys))
const where = $derived(
  `${visibly(place.file)}${place.line === undefined ? '' : `, line ${place.line}`}`,
)
</script>

<li aria-label={where}>
  <p><code>{where}</code> <strong>{why}</strong></p>
  {#if lines.length > 0}
    <div class="code">
      {#each lines as line (line.number)}
        <div class={['line', line.isThere && 'there']}>
          <span class="number" aria-hidden="true">{line.number}</span>
          <span class="text">
            {#each line.parts as part}{#if part.hidden && !isShown}<span class="cover"
                  ><span aria-hidden="true">••••••</span><span class="unseen">hidden</span></span
                >{:else if part.hidden}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}
          </span>
        </div>
      {/each}
    </div>
    {#if isHidden}
      <button onclick={() => (isShown = !isShown)}>{isShown ? 'Hide it again' : 'Show what is hidden'}</button>
    {/if}
  {:else if file?.text !== undefined}
    <details>
      <summary>Read the file</summary>
      <pre>{visibly(file.text)}</pre>
    </details>
  {:else if file}
    <p class="quiet">
      Flab can’t show it here. Open <code>{visibly(place.file)}</code> in your Flab repository and look
      at it.
    </p>
  {/if}
  <label>
    <input type="checkbox" checked={looked} onchange={(event) => onLooked(event.currentTarget.checked)} />
    <span>I looked at it <span class="unseen">({where}, {why})</span></span>
  </label>
</li>

<style>
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    min-width: 0;
    padding: 12px 0;
    border-top: var(--flab-shape-border) solid var(--flab-line);
    overflow-wrap: anywhere;
  }

  .code {
    padding: 8px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.6 var(--flab-type-code);
  }

  .line {
    display: grid;
    grid-template-columns: 4ch minmax(0, 1fr);
    gap: 8px;
  }

  .number {
    color: var(--flab-text-quiet);
    text-align: right;
  }

  .text {
    white-space: pre-wrap;
  }

  .there {
    font-weight: 600;
  }

  .cover {
    padding: 0 4px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: 3px;
  }

  mark {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  button {
    justify-self: start;
  }

  summary,
  label {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  input {
    width: 20px;
    height: 20px;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  pre {
    margin: 0;
    padding: 8px 10px;
    overflow: auto;
    max-height: 320px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    white-space: pre-wrap;
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
