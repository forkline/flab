<script lang="ts">
/** A value that is written freely. It is saved with Enter or on leaving the field. */
import { leadTo } from '../form/lead.ts'

interface Props {
  id: string
  describes: string | undefined
  value: string
  placeholder?: string
  wrong: boolean
  onSave(text: string): Promise<void>
}

const { id, describes, value, placeholder, wrong, onSave }: Props = $props()

let typed = $derived(value)
/** What is being written now. Enter also ends a change, so both come. */
let writing: string | undefined

async function save() {
  const text = typed.trim()
  if (text === value || text === writing) return
  writing = text
  await onSave(text)
  if (writing === text) writing = undefined
  // Whoever is still there reads what became of it.
  if (document.activeElement?.id === id) await leadTo(id)
}
</script>

<input
  {id}
  aria-describedby={describes}
  aria-invalid={wrong ? true : undefined}
  spellcheck="false"
  autocomplete="off"
  autocapitalize="off"
  {placeholder}
  bind:value={typed}
  onchange={() => void save()}
  onkeydown={(event) => {
    if (event.key === 'Enter') void save()
  }}
>
