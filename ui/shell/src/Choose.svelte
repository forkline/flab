<script lang="ts">
import { tick } from 'svelte'
import type { Attributes } from './Field.svelte'

interface Props {
  attributes: Partial<Attributes>
  value: string
  options: readonly (string | [value: string, words: string])[]
  /** Something else can be typed, because nobody knows all of them. */
  free?: boolean
  /** What stands for nothing. Without it, something has to be chosen. */
  none?: string
  onChange(value: string): void
}

const { attributes, value, options, free = false, none, onChange }: Props = $props()

const id = $props.id()
const pairs = $derived(options.map((one) => (typeof one === 'string' ? ([one, one] as const) : one)))
const isKnown = $derived(value === '' || pairs.some(([known]) => known === value))

async function change({ currentTarget: field }: { currentTarget: HTMLInputElement | HTMLSelectElement }) {
  onChange(field.value.trim())
  await tick()
  // It shows what is in the file. One that adds something is empty again, and keeps the focus.
  field.value = value
}
</script>

{#if free}
  <input
    {...attributes}
    {value}
    list={id}
    placeholder={none}
    autocomplete="off"
    spellcheck="false"
    onchange={change}
  >
  <datalist {id}>
    {#each pairs as [value, words] (value)}<option {value}>{words}</option>{/each}
  </datalist>
{:else}
  <select {...attributes} {value} onchange={change}>
    {#if none !== undefined || value === ''}<option value="">{none ?? 'Choose one'}</option>{/if}
    <!-- A file can have something that isn't known, and it isn't replaced without a word. -->
    {#if !isKnown}<option {value}>{value}</option>{/if}
    {#each pairs as [value, words] (value)}<option {value}>{words}</option>{/each}
  </select>
{/if}
