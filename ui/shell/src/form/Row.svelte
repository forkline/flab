<script lang="ts" module>
export type Tone = 'good' | 'attention' | 'bad' | 'quiet'
</script>

<script lang="ts">
/**
 * One thing in one line: its name, what it is now, and a word only if somebody has to do something.
 * A press on the line opens what can be done about it.
 */
import type { Snippet } from 'svelte'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'

interface Props {
  /** The end of its `id`, for who leads here. */
  key: string
  title: string
  /** Below the name: where it is from, or what it is for. */
  about?: string | undefined
  /** What it is now, in a few words. */
  value?: string | undefined
  /** A word for what is wrong or missing. Without one, all is fine. */
  state?: string | undefined
  tone?: Tone
  /** A sign before the name, for a step. Its words are in `done`. */
  mark?: 'done' | 'next' | 'later' | undefined
  open?: boolean
  /** Another one after what was written here is saved. Until then it stays, also while closed. */
  fresh?: number
  /** Without it, the line can't be opened. */
  onToggle?: (() => void) | undefined
  children?: Snippet
}

const {
  key,
  title,
  about,
  value,
  state: word,
  tone = 'quiet',
  mark,
  open = false,
  fresh = 0,
  onToggle,
  children,
}: Props = $props()
const id = $props.id()
/** The `fresh` for which somebody wrote something. */
let written = $state<number>()
</script>

{#snippet line()}
  {#if mark}
    <span class={['mark', mark]} aria-hidden="true">
      {#if mark === 'done'}<Icon path="M5 12.5l4.500 4.500L19 7.500" size={16} />{/if}
    </span>
  {/if}
  <span class="what">
    <b id="{id}-name">{visibly(title)}</b>
    {#if mark === 'done'}<span class="unseen">, done</span>{/if}
    {#if about}<span class="small quiet">{visibly(about)}</span>{/if}
  </span>
  {#if word}<span class={['label', tone]}>{word}</span>{/if}
  {#if value}<span class="value quiet">{visibly(value)}</span>{/if}
{/snippet}

<li class={['row', open && 'open']} id="row-{key}" tabindex="-1" aria-labelledby="{id}-name">
  {#if onToggle}
    <button type="button" class="line" aria-expanded={open} onclick={onToggle}>
      {@render line()}
      <span class="arrow"><Icon path="M6 9l6 6 6-6" size={16} /></span>
    </button>
  {:else}
    <div class="line">{@render line()}</div>
  {/if}
  {#if children && (open || written === fresh)}
    {#key fresh}
      <div class="inside" hidden={!open} oninput={() => (written = fresh)}>{@render children()}</div>
    {/key}
  {/if}
</li>

<style>
  .row + :global(.row) {
    border-top: 1px solid var(--flab-line);
  }

  .line {
    display: flex;
    align-items: center;
    gap: 4px 12px;
    width: 100%;
    min-height: 52px;
    padding: 8px 16px;
    border-radius: 0;
    background: none;
    font-weight: inherit;
    text-align: left;
  }

  button.line:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  button.line:focus-visible {
    outline-offset: -2px;
  }

  .what {
    display: grid;
    flex: 1 1 auto;
    min-width: 0;
  }

  b {
    font-weight: 600;
  }

  .value {
    /* A long name beside it doesn't break its words. */
    flex: none;
    max-width: 60%;
    text-align: right;
  }

  .label {
    flex: none;
  }

  .arrow {
    display: grid;
    flex: none;
    color: var(--flab-text-quiet);
  }

  .open > .line .arrow {
    transform: scaleY(-1);
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 2px solid var(--flab-line);
    border-radius: 999px;
  }

  .mark.done {
    border-color: transparent;
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .mark.next {
    border-color: var(--flab-selected-text);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .inside {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    padding: 4px 16px 20px;
  }

  .inside[hidden] {
    display: none;
  }

  @media (width < 560px) {
    .value {
      max-width: 45%;
    }
  }
</style>
