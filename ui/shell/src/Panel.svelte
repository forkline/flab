<script lang="ts">
import type { Snippet } from 'svelte'
import type { HTMLAttributes } from 'svelte/elements'
import { kindColor } from './kinds.ts'

interface Props extends HTMLAttributes<HTMLElement> {
  title: string
  /** What the panel is about, in the colour of its kind. */
  /** What it is about: the word for its kind, and which one. */
  subject?: { kind: string; word: string; name: string }
  buttons?: Snippet
  children: Snippet
}

const { title, subject, buttons, children, ...rest }: Props = $props()
</script>

<section aria-label={title} {...rest}>
  <header>
    <h2 class="panel-title">{title}</h2>
    {#if subject}
      <span class="subject" style:color={kindColor(subject.kind)}>
        <!-- The space is outside: at the end of an element, Svelte drops it. -->
        <span><span class="kind">{subject.word}</span> {subject.name}</span>
      </span>
    {/if}
    {@render buttons?.()}
  </header>
  {@render children()}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    box-shadow: var(--flab-shape-shadow);
  }

  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    padding: 0 var(--flab-space-panel);
    border-bottom: var(--flab-shape-title-line) solid var(--flab-line);
  }

  /* The title is whole before anything else gets room, and a long one of a narrow panel is cut. */
  h2 {
    flex: 0 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The menu and the close button are in the corner. All else stands beside the title, and what the
     panel is about comes after it. */
  header > :global(:is(.menu, .close)) {
    order: 2;
    margin-left: auto;
  }

  header > :global(.menu ~ .close) {
    margin-left: 0;
  }

  /* It has what the title and the buttons leave. Its gap is its own, so that it takes nothing when it
     is gone. */
  .subject {
    order: 1;
    container-type: inline-size;
    flex: 1 1 0;
    min-width: 0;
    margin-left: -10px;
    font-size: 12.5px;
    font-weight: 700;
  }

  .subject > span {
    display: block;
    padding-left: 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Which one it is matters more than what kind, which its colour says too. */
  @container (width < 130px) {
    .kind {
      display: none;
    }
  }

  /* A letter or two of it say nothing. */
  @container (width < 58px) {
    .subject > span {
      display: none;
    }
  }
</style>
