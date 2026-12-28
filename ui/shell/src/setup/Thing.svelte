<script lang="ts" module>
export type Tone = 'good' | 'attention' | 'bad' | 'quiet'
</script>

<script lang="ts">
/** One thing that Flab found or has set up: its name, its state in a word, facts, and what to do. */
import type { Snippet } from 'svelte'
import { visibly } from '../visibly.ts'

interface Props {
  /** The end of its `id`, for who leads here. */
  key: string
  name: string
  state: string
  tone: Tone
  /** A second word, such as that new conversations use it. */
  also?: string | undefined
  children?: Snippet
  actions?: Snippet | undefined
  /** A form that was opened from here. */
  below?: Snippet | undefined
}

const { key, name, state, tone, also, children, actions, below }: Props = $props()
const id = $props.id()
</script>

<li class="thing" id="setup-{key}" tabindex="-1" aria-labelledby="{id}-name">
  <p class="name">
    <b id="{id}-name">{visibly(name)}</b>
    <span class={['label', tone]}>{state}</span>
    {#if also}<span class="label">{also}</span>{/if}
  </p>
  <!-- Beside the name and its state, so that no long line below pushes it away from them. -->
  {#if actions}<div class="flab-act buttons">{@render actions()}</div>{/if}
  <div class="facts">{@render children?.()}</div>
  {#if below}<div class="below">{@render below()}</div>{/if}
</li>
