<script lang="ts">
/** Beside the title, so that no panel moves down when it appears. */
interface Props {
  /** Missing where nothing can be kept, such as with sample data. */
  onKeep?: (() => void) | undefined
  onPutBack(): void
}

const { onKeep, onPutBack }: Props = $props()
</script>

<fieldset aria-label="Changed for now">
  <span class="quiet">Changed for now</span>
  {#if onKeep}<button onclick={onKeep}>Keep</button>{/if}
  <button onclick={onPutBack}>Put back</button>
</fieldset>

<style>
  fieldset {
    display: flex;
    margin: 0;
    padding: 0;
    border: 0;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
</style>
