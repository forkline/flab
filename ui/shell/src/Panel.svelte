<script lang="ts">
import type { Snippet } from 'svelte'
import type { HTMLAttributes } from 'svelte/elements'
import { kindColor } from './kinds.ts'

interface Props extends HTMLAttributes<HTMLElement> {
  title: string
  /** In place of the title for the eye, such as which conversation it is. */
  heading?: string | undefined
  /** What the person has to know about all of it, such as that it's a preview. */
  tag?: string | undefined
  /** What the color of the tag says. */
  tone?: 'attention' | 'waits' | 'good' | 'bad' | undefined
  /** What it is about: the word for its kind, and which one. */
  subject?: { kind: string; word: string; name: string }
  buttons?: Snippet
  /** Only its title is there, and only for a screen reader. */
  isBare?: boolean
  /** Before the title: a way back. */
  before?: Snippet | undefined
  children: Snippet
  element?: HTMLElement | undefined
}

let {
  title,
  heading,
  tag,
  tone = 'attention',
  subject,
  buttons,
  before,
  isBare = false,
  children,
  element = $bindable(),
  ...rest
}: Props = $props()
const tagId = $props.id()
</script>

<section bind:this={element} aria-label={title} {...rest}>
  {#if isBare}
    <h2 class="words">{title}</h2>
  {:else}
    <header>
      {@render before?.()}
      <!-- Flab can bring the keyboard here. -->
      <h2
        class="panel-title"
        title={heading}
        tabindex="-1"
        aria-describedby={tag ? tagId : undefined}>{heading ?? title}</h2
      >
      {#if tag}<span class="tag" id={tagId} data-tone={tone}>{tag}</span>{/if}
      {#if subject}
        <span class="subject" style:color={kindColor(subject.kind)}>
          <!-- The space is outside: at the end of an element, Svelte drops it. -->
          <span><span class="kind">{subject.word}</span> {subject.name}</span>
        </span>
      {/if}
      {@render buttons?.()}
    </header>
  {/if}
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
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-height: 44px;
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

  /* What is hidden from the eye is placed within it, so it can’t widen the page. */
  section:has(> .words) {
    position: relative;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .tag {
    flex: none;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12.5px;
    font-weight: 700;
  }

  .tag[data-tone='good'] {
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .tag[data-tone='bad'] {
    background: var(--flab-bad-fill);
    color: var(--flab-bad-text);
  }

  /* On a phone the title needs the room. What is in the panel says it too, and a screen reader hears it. */
  @media (width < 760px) {
    .tag:not([data-tone='attention']) {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      padding: 0;
      clip-path: inset(50%);
    }
  }

  /* The menu and the close button are in the corner. All else stands beside the title, and what the
     panel is about comes after it. */
  header > :global(:is(.menu, .close)) {
    order: 2;
    margin-left: auto;
  }

  header
    > :global(:is(.menu ~ .close, .your-changes ~ *, .your-editor ~ :is(.menu, .your-terminal), .your-terminal ~ .menu)) {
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
