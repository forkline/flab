<script lang="ts">
/**
 * Each action of Flab with its keys. A press on "Change" records the next keys that are pressed, and
 * what can't be used says why. See `keys.ts`.
 */
import { tick } from 'svelte'
import { chosenKeys } from '../keys.svelte.ts'
import { ACTIONS, type Action, type ActionId, chordOf, refusal, taken, takenBy } from '../keys.ts'
import type { SettingChange } from '../ready.ts'
import { type ReadyNow, takingBack } from '../setup/now.svelte.ts'
import { visibly } from '../visibly.ts'
import Saved from './Saved.svelte'
import { Saving } from './saving.svelte.ts'
import type { Values } from './values.svelte.ts'

interface Props {
  ready: ReadyNow
  values: Values
}

const { ready, values }: Props = $props()

const actions = Object.entries(ACTIONS) as [ActionId, Action][]

/** `settings.json` says keys for it, whether they count or not. */
const isSet = (id: ActionId) => {
  const written = ready.now?.settings.keys
  return !!written && typeof written === 'object' && Object.hasOwn(written, id)
}
const set = $derived(actions.filter(([id]) => isSet(id)).map(([id]) => id))

let recording = $state<ActionId>()
/** Why the last keys that were pressed don't do. */
let refused = $state<{ id: ActionId; words: string }>()
const all = new Saving()

function record(id: ActionId, button: HTMLElement) {
  // Safari and WebKit give a button the keyboard only if asked.
  button.focus()
  // Such as the click that comes of Space, after that was refused.
  if (recording === id) return
  recording = id
  refused = undefined
}

function stop() {
  recording = undefined
  refused = undefined
}

const alone = ['Control', 'Shift', 'Alt', 'AltGraph', 'Meta', 'CapsLock', 'Dead', 'Process']

function press(event: KeyboardEvent, id: ActionId) {
  if (recording !== id) return
  // It goes on to the next control, as everywhere.
  if (event.key === 'Tab') return stop()
  // Nothing else of the page acts on what is recorded.
  event.preventDefault()
  event.stopPropagation()
  if (event.repeat || event.isComposing || alone.includes(event.key)) return
  const chord = chordOf(event)
  if (chord === 'Escape') return stop()
  const other = takenBy(chord, id, chosenKeys.now.keys)
  const why = refusal(chord, id) ?? (other && taken(chord, other))
  if (why) {
    refused = { id, words: why }
    return
  }
  stop()
  void values.save(`keys.${id}`, chord === ACTIONS[id].usual ? undefined : chord)
}

async function usual(id: ActionId, button: HTMLElement) {
  const { usual } = ACTIONS[id]
  const other = takenBy(usual, id, chosenKeys.now.keys)
  if (other) {
    refused = { id, words: taken(usual, other) }
    return
  }
  stop()
  const row = button.closest('.setting')
  await values.save(`keys.${id}`, undefined)
  // The button has gone with the keys that it took back.
  await tick()
  if (document.activeElement === document.body) row?.querySelector('button')?.focus()
}

/** One step, which one "Undo" takes back. */
function allUsual() {
  stop()
  const names = set.map((id) => `keys.${id}` as const)
  return all.save(async () => {
    const changes: SettingChange[] = []
    for (const name of names) changes.push(await ready.ready.set({ name, usual: true }))
    await ready.read()
    return async () => {
      try {
        for (const change of changes.toReversed()) await ready.ready.set(takingBack(change))
      } finally {
        await ready.read()
      }
    }
  })
}
</script>

<div class="card">
  <p class="help small quiet">
    They hold everywhere in Flab, also while a tool has the keyboard, except those for arranging.
    <code>Ctrl</code> is ⌘ too on a Mac.
  </p>
  <ul>
    {#each actions as [id, { name }] (id)}
      {const saving = $derived(values.saving(`keys.${id}`))}
      <li class="setting" id="setting-keys-{id}">
        <div class="line">
          <span class="name">{name}</span>
          <kbd>{chosenKeys.of(id)}</kbd>
          <div class="buttons">
            <button
              class={{ recording: recording === id }}
              aria-label={recording === id ? `Press the new keys of ${name}` : `Change the keys of ${name}`}
              onclick={(event) => record(id, event.currentTarget)}
              onkeydown={(event) => press(event, id)}
              onkeyup={(event) => recording === id && event.preventDefault()}
              onblur={() => recording === id && stop()}
            >
              {recording === id ? 'Press the keys…' : 'Change'}
            </button>
            {#if isSet(id)}
              <button aria-label="Usual keys for {name}" onclick={(event) => void usual(id, event.currentTarget)}>
                Usual
              </button>
            {/if}
          </div>
        </div>
        <p class="unseen" role="status">{recording === id ? 'Press the new keys, or Escape to leave them.' : ''}</p>
        {#if refused?.id === id}<p class="note" role="alert">{visibly(refused.words)}</p>{/if}
        <Saved {saving} title="the keys of {name}" />
        {#if saving.problem}<p class="note" role="alert">{visibly(saving.problem)}</p>{/if}
      </li>
    {/each}
  </ul>
  {#if set.length > 0 || all.saved || all.problem}
    <div class="group">
      {#if set.length > 0}
        <div class="buttons"><button onclick={() => void allUsual()}>Usual keys for all</button></div>
      {/if}
      <Saved saving={all} title="all keys" />
      {#if all.problem}<p class="note" role="alert">{visibly(all.problem)}</p>{/if}
    </div>
  {/if}
</div>
{#if chosenKeys.now.problems.length > 0}
  <section class="card" aria-label="Keys in settings.json that don’t count">
    <h3>In settings.json, and not used</h3>
    <ul>
      {#each chosenKeys.now.problems.slice(0, 20) as problem, at (at)}<li>{visibly(problem)}</li>{/each}
    </ul>
  </section>
{/if}

<style>
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }

  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px 16px;
    min-height: 44px;
  }

  .name {
    font-weight: 600;
  }

  kbd {
    justify-self: end;
    padding: 4px 8px;
    border: 1px solid var(--flab-line);
    border-radius: 6px;
    font: var(--flab-type-size-code) var(--flab-type-code);
    white-space: nowrap;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  button.recording {
    border-color: var(--flab-selected-text);
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  /* On a phone the buttons have a line of their own. */
  @media (width < 760px) {
    .line {
      grid-template-columns: minmax(0, 1fr) auto;
    }

    .buttons {
      grid-column: 1 / -1;
    }

    /* So that the buttons are seen to belong to the name above them. */
    ul {
      gap: 24px;
    }
  }
</style>
