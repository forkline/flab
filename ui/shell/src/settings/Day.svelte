<script lang="ts">
import type { SettingData } from '../ready.ts'
import type { Page } from '../setup/page.svelte.ts'
import { visibly } from '../visibly.ts'
import Saved from './Saved.svelte'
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

const telling = $derived(values.saving('notifications'))
const tells = $derived(page.now.settings.values.notifications.value === true)
const silent = $derived(page.now.no_notifications)

async function tell(box: HTMLInputElement) {
  await values.save('notifications', box.checked)
  // It shows what Flab has, also if that couldn't be saved.
  if (!telling.busy) box.checked = tells
}
</script>

<div class="card">
  <div class="setting" id="setting-notifications">
    {#if silent}
      <h3>Notifications</h3>
      <p class="help small quiet">{visibly(silent)} So none says that a conversation waits for you.</p>
    {:else}
      <label class="choice">
        <input
          id="notifications"
          type="checkbox"
          checked={tells}
          aria-describedby="notifications-help"
          onchange={(event) => void tell(event.currentTarget)}
        >
        Notifications
      </label>
      <p id="notifications-help" class="help small quiet">
        When a conversation asks or comes back while you don’t look at it, on the computer that runs
        Flab. Without its text.
      </p>
      <Saved saving={telling} title="the notifications" />
      {#if telling.problem}<p class="note" role="alert">{visibly(telling.problem)}</p>{/if}
    {/if}
  </div>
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
