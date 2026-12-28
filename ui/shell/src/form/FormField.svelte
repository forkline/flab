<script lang="ts">
/** Every field of Setup and Settings: its name, its control, one line of help, and what is wrong. */
import type { Snippet } from 'svelte'
import { visibly } from '../visibly.ts'
import Words from './Words.svelte'

interface Props {
  /** The id of the control. */
  id: string
  label: string
  /** It can be left empty. */
  optional?: boolean
  /** One short line, and only if the name of the field doesn't say it. */
  help?: string | undefined
  /** Such as `kim, noor`. It stays to be seen while somebody types. */
  example?: string | undefined
  error?: string | undefined
  /** Gets the ids of what describes the control. */
  children: Snippet<[string | undefined]>
}

const { id, label, optional = false, help, example, error, children }: Props = $props()

const describes = $derived(
  [error && `${id}-error`, (help || example) && `${id}-help`].filter(Boolean).join(' ') || undefined,
)
</script>

<div class="field">
  <label for={id}>
    {visibly(label)}{#if optional}{' '}<span class="quiet optional">optional</span>{/if}
  </label>
  {@render children(describes)}
  {#if error}<p id="{id}-error" class="wrong small"><Words text={error} /></p>{/if}
  {#if help || example}
    <p id="{id}-help" class="help small quiet">
      {#if help}<span>{visibly(help)}</span>{/if}
      {#if example}<span>
        Such as <code>{#each visibly(example).split(' ') as word, at (at)}{at ? ' ' : ''}<span class="word">{word}</span>{/each}</code>
      </span>{/if}
    </p>
  {/if}
</div>

<style>
  .optional {
    font-weight: 400;
  }

  .help > span {
    display: block;
  }

  /* No line ends inside of a word such as `-author:@me`, unless it is longer than a line. */
  .word {
    display: inline-block;
    max-width: 100%;
  }

  .wrong {
    color: var(--flab-bad-text);
    font-weight: 600;
  }
</style>
