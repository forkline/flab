<script lang="ts">
/** How many files a conversation changed. A press shows their lines. */
interface Props {
  files: number
  onChange?: (() => void) | undefined
}

const { files, onChange }: Props = $props()
const words = $derived(files === 1 ? '1 file changed' : `${files} files changed`)
</script>

{#if onChange}
  <button class="inline" onclick={onChange}>{words}</button>
{:else}
  <b>{words}</b>
{/if}

<style>
  /* It stands in a sentence, so it is as high as its words. */
  button {
    display: inline;
    min-height: 0;
    padding: 0;
    border-radius: 4px;
    background: none;
    color: var(--flab-selected-text);
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, currentcolor 35%, transparent);
    text-underline-offset: 3px;
  }

  button:hover {
    box-shadow: none;
    text-decoration-color: currentcolor;
  }

  @media (pointer: coarse) {
    button {
      padding: 8px 0;
    }
  }
</style>
