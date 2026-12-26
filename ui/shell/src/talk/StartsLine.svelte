<script lang="ts">
/**
 * Stays in sight at the field: what a repository starts by itself is in the form above, which can be
 * scrolled out of sight, and a message can be written and sent without it.
 */
import type { ClaudeStarts } from './source.ts'

interface Props {
  /** `looking` until Flab has looked at the folder, and `failed` if it couldn’t. */
  starts: ClaudeStarts[] | 'looking' | 'failed'
  onSee(): void
}

const { starts, onSee }: Props = $props()

const words = $derived.by(() => {
  if (starts === 'looking') return 'Flab is still looking at what this repository starts by itself.'
  if (starts === 'failed') return 'Flab can’t tell what this repository starts by itself.'
  const count = starts.filter(({ kind }) => kind !== 'unknown').length
  if (count === 0) return 'Flab can’t say all that Claude Code starts or uses of this repository.'
  const things = count === 1 ? '1 thing' : `${count} things`
  const rest = count < starts.length ? ' There may be more.' : ''
  return `Claude Code starts or uses ${things} of this repository without asking you.${rest}`
})
</script>

<div class="line small">
  <span role="status">{words}</span>
  <!-- In the sentence, so that the line takes no more room from the choices than it has to. -->
  {#if Array.isArray(starts)}
    <button type="button" onclick={onSee}>See them</button>
  {/if}
</div>

<style>
  .line {
    padding: 6px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  /* As easy to hit as any button, without making its line higher. */
  button {
    min-height: 44px;
    margin-block: -12px;
    padding: 0 4px;
    background: none;
    color: inherit;
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
</style>
