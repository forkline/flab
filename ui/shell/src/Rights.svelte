<script lang="ts">
import type { Right } from './rights.ts'

/** What a tool that an agent wrote may do, which the person sees before its code runs. */
interface Props {
  /** Of the tool. */
  title: string
  rights: Right[]
  /** The person has seen others of it before, or has the tool. */
  isMore: boolean
  onSeen(): void
}

const { title, rights, isMore, onSeen }: Props = $props()
const id = $props.id()
</script>

<section aria-labelledby="{id}-title">
  <h3 id="{id}-title">Before you see “{title}”</h3>
  <p>
    An agent wrote this tool, and Flab trusts it no more than one from a stranger. It can’t reach the
    network or your files by itself. {isMore ? 'This is new, and it may:' : 'It may:'}
  </p>
  <ul>
    {#each rights as { key, words, exactly } (key)}
      <li>{words}{#if exactly}<pre>{exactly}</pre>{/if}</li>
    {/each}
  </ul>
  <button onclick={onSeen}>Show the preview</button>
</section>

<style>
  section {
    display: grid;
    gap: 14px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
  }

  ul {
    display: grid;
    gap: 6px;
    padding-left: 20px;
    list-style: disc;
  }

  button {
    justify-self: start;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }
</style>
