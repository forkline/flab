<script lang="ts">
/** A value that is written freely. It is saved with its button or on leaving the field. */
interface Props {
  /** The id of what names the field. */
  name: string
  about: string
  value: string
  placeholder?: string
  type?: 'text' | 'number'
  onSave(text: string): void
}

const { name, about, value, placeholder, type = 'text', onSave }: Props = $props()

const saved = $derived(value)
let typed = $derived(saved)

function save() {
  if (typed.trim() !== saved) onSave(typed.trim())
}
</script>

<form
  class="value"
  onsubmit={(event) => {
    event.preventDefault()
    save()
  }}
>
  <input
    {type}
    min={type === 'number' ? 0 : undefined}
    step={type === 'number' ? 'any' : undefined}
    aria-labelledby={name}
    aria-describedby={about}
    spellcheck="false"
    autocomplete="off"
    autocapitalize="off"
    {placeholder}
    bind:value={() => typed, (text) => (typed = String(text ?? ''))}
    onchange={save}
  >
  <button aria-describedby={name}>Save</button>
</form>
