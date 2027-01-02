<script lang="ts">
/**
 * Gives a conversation a title of your own, or takes it away again. See
 * `docs/decisions/0061-a-conversation.md`.
 */
import type { ConversationSummary } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import { modal } from '../hands.ts'
import { visibly } from '../visibly.ts'
import type { TalkServices } from './services.ts'

interface Props {
  services: TalkServices
  talk: Pick<ConversationSummary, 'ref' | 'title'>
  onClose(): void
}

const { services, talk, onClose }: Props = $props()
const { talks, forms } = untrack(() => services)

/** As many characters as a title has in Flab, counted as the core counts them. */
const LONGEST = 200

const me = Symbol('rename')
forms.add(me)
onDestroy(() => forms.delete(me))

let dialog = $state<HTMLDialogElement>()
/** As it was when the form opened, so that no other one comes under what is typed. */
const was = untrack(() => talk.title)
let title = $state(was)
let busy = $state(false)
let problem = $state<string>()

/** As `maxlength` does, which would count an emoji twice: what went in gives way. */
function keepShort(event: Event & { currentTarget: HTMLInputElement }) {
  const field = event.currentTarget
  const over = [...field.value].length - LONGEST
  // Words that are still being composed stay until they are done.
  if (over > 0 && !(event instanceof InputEvent && event.isComposing)) {
    const caret = field.selectionStart ?? field.value.length
    const kept = [...field.value.slice(0, caret)].slice(0, -over).join('')
    field.value = kept + field.value.slice(caret)
    field.setSelectionRange(kept.length, kept.length)
  }
  title = field.value
}

async function save(event: Event) {
  event.preventDefault()
  if (busy) return
  // Saved unchanged, the engine's title would count as yours and never change again.
  if (title === was) return dialog?.close()
  busy = true
  problem = undefined
  const result = await talks.change(talk.ref.id, { title })
  busy = false
  if (result.result === 'done') dialog?.close()
  else problem = result.reason ? visibly(result.reason) : 'Flab didn’t answer. Try it again.'
}
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => {
    const back = modal(element)
    // Not when the field gets the focus: WebKit puts the caret at the start after that.
    element.querySelector('input')?.select()
    return back
  }}
  aria-labelledby="rename-title"
  onclose={onClose}
>
  <form novalidate onsubmit={save}>
    <h2 id="rename-title" class="panel-title">Rename the conversation</h2>
    <label for="rename-field">Title</label>
    <!-- svelte-ignore a11y_autofocus: it is what this is for -->
    <input
      id="rename-field"
      autofocus
      autocomplete="off"
      aria-describedby="rename-empty"
      value={title}
      oninput={keepShort}
      oncompositionend={keepShort}
    >
    <p id="rename-empty" class="small quiet">
      Leave it empty for the title that the engine gives, or else the beginning of your first
      message.
    </p>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    <div class="buttons">
      <button type="button" onclick={() => dialog?.close()}>Close</button>
      <button type="submit" class="main" aria-disabled={busy}>Save</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(460px, 100vw - 24px);
  }

  form {
    display: grid;
    gap: 8px;
  }

  h2,
  p {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  label {
    font-weight: 600;
  }

  input {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
