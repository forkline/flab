<script lang="ts">
import type { SettingData } from '../ready.ts'
import type { Page } from '../setup/page.svelte.ts'
import Setting from './Setting.svelte'
import TextValue from './TextValue.svelte'
import type { Values } from './values.svelte.ts'

interface Props {
  page: Page
  values: Values
  /** The form of what closes the day. Missing where there is none. */
  onEndOfDay?: (() => void) | undefined
}

const { page, values, onEndOfDay }: Props = $props()

const text = (data: SettingData) =>
  data === null ? '' : typeof data === 'object' ? data.path : String(data)
const saving = $derived(values.saving('daily_file'))
</script>

<div class="card">
  <Setting
    id="daily_file"
    title="Daily file"
    help="Today shows its agenda and tasks. Flab only reads it."
    example={'~/notes/{year}/{month}/{day}.md'}
    {saving}
  >
    {#snippet children(describes)}
      <TextValue
        id="daily_file"
        {describes}
        wrong={saving.problem !== undefined}
        value={text(page.now.settings.values.daily_file.value)}
        onSave={(typed) => values.save('daily_file', typed || undefined)}
      />
    {/snippet}
  </Setting>
  {#if onEndOfDay}
    <div class="group">
      <h3>End of the day</h3>
      <p class="help small quiet">A conversation that closes your day, at a time that you choose.</p>
      <div class="buttons"><button onclick={onEndOfDay}>Set up the end of the day</button></div>
    </div>
  {/if}
</div>
