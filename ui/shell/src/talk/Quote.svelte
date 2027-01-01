<script lang="ts">
/** One line of a conversation with the words that were found in it, which are always in view. */
import type { FoundIn } from './source.ts'
import { nearWords, roomBefore } from './words.ts'

const { text }: { text: FoundIn['hits'][number]['text'] } = $props()

let quote = $state<HTMLElement>()
/** Letters are of very different widths, so what fits before the words is measured. */
let step = $state(0)
let resized = $state(0)
$effect(() => {
  void [text, resized]
  const words = quote?.querySelector('mark')?.getBoundingClientRect()
  const line = quote?.getBoundingClientRect()
  if (!words || !line || step === roomBefore.length - 1) return
  // Text can go in both directions. Half a pixel is from rounding.
  if (words.left < line.left - 0.5 || words.right > line.right + 0.5) step++
})
</script>

<svelte:window onresize={() => { step = 0; resized++ }} />

<q bind:this={quote} dir="auto">{#each nearWords(text, roomBefore[step] ?? 0) as piece, at (at)}{#if piece.found}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}</q>

<style>
  q {
    flex: 1;
    overflow: hidden;
    min-width: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  mark {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
