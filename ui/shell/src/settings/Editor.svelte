<script lang="ts">
/** Which editor opens the folder of a conversation. See `docs/decisions/0109-open-in-your-editor.md`. */
import { untrack } from 'svelte'
import { sentence } from '../api.ts'
import Words from '../form/Words.svelte'
import type { ReadyNow } from '../setup/now.svelte.ts'
import type { YourEditor } from '../talk/your-editor.svelte.ts'
import { visibly } from '../visibly.ts'
import Setting from './Setting.svelte'
import type { Values } from './values.svelte.ts'

const { ready, values, yours }: { ready: ReadyNow; values: Values; yours: YourEditor } = $props()

/** As people know them, for one that isn't there, which Flab doesn't list. */
const names: Record<string, string> = {
  vscode: 'VS Code',
  'vscode-insiders': 'VS Code Insiders',
  vscodium: 'VSCodium',
}

const chosen = $derived((ready.now?.settings.values.editor.value ?? '') as string)
const editors = $derived(yours.here?.editors ?? [])
const isGone = $derived(
  yours.here !== undefined && chosen !== '' && !editors.some(({ id }) => id === chosen),
)

// Also after Undo, and after a change elsewhere.
$effect(() => {
  void chosen
  untrack(() => void yours.read())
})
</script>

<svelte:window onfocus={() => void yours.read()} />

<div class="card">
  <Setting
    id="editor"
    title="Your editor"
    help="Opens the folder of a conversation, from its title."
    saving={values.saving('editor')}
  >
    {#snippet children(describes)}
      <select
        id="editor"
        aria-describedby={[describes, yours.here?.problem && 'editor-problem'].filter(Boolean).join(' ') || undefined}
        value={chosen}
        onchange={({ currentTarget }) => void values.save('editor', currentTarget.value || undefined)}
      >
        <option value="">
          The first one that is there{editors[0] ? ` (${visibly(editors[0].name)})` : ''}
        </option>
        {#each editors as { id, name } (id)}<option value={id}>{visibly(name)}</option>{/each}
        {#if chosen && !editors.some(({ id }) => id === chosen)}
          <option value={chosen}>{names[chosen] ?? visibly(chosen)}{isGone ? ', not available' : ''}</option>
        {/if}
      </select>
    {/snippet}
  </Setting>
  {#if yours.here?.problem}
    <p id="editor-problem" class={['small', isGone ? 'note' : 'quiet']}>
      <!-- One child, because a note lays out its children below each other. -->
      <span><Words text={sentence(yours.here.problem)} /></span>
    </p>
  {/if}
</div>
