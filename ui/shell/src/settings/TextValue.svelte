<script lang="ts">
/** A value that is written freely. It is saved with its button or on leaving the field. */
interface Props {
  /** The id of what names the field. */
  name: string
  about: string
  value: string
  placeholder?: string
  type?: 'text' | 'number'
  onSave(text: string): Promise<void>
}

const { name, about, value, placeholder, type = 'text', onSave }: Props = $props()

const saved = $derived(value)
let typed = $derived(saved)

/** What is being written now. Enter and "Save" also end a change, so both come twice. */
let writing: string | undefined

async function save() {
  const text = typed.trim()
  if (text === saved || text === writing) return
  writing = text
  await onSave(text)
  if (writing === text) writing = undefined
}
</script>

<form
  class="value"
  onsubmit={(event) => {
    event.preventDefault()
    void save()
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
    onchange={() => void save()}
  >
  <button aria-describedby={name}>Save</button>
</form>
