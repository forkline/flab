<script lang="ts">
/**
 * Where a person writes to a foreman that works elsewhere: below whichever tool shows the
 * conversation, and outside its frame. Each send is one press of a button here, and names what was
 * on the screen. See "Talking" in `docs/decisions/0084-forkline-on-the-map.md`.
 */
import type { Conversation, Pressed, Ref, There, ThereChange } from '@forkline/flab-tool'
import { onDestroy, tick, untrack } from 'svelte'
import { type FlabApi, Refusal } from '../api.ts'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import { copyInstruction } from './copy-blocks.ts'
import GoalPaste from './GoalPaste.svelte'
import { createGuard } from './guard.svelte.ts'
import type { TalkServices } from './services.ts'
import type { Press, Pressing } from './source.ts'
import { draftOf } from './there.ts'
import { since, stateOfThere } from './there-words.ts'

interface Props {
  /** For the ids of elements. The field has this one itself. */
  id: string
  api: FlabApi
  services: TalkServices
  conversation: Ref
  /** Shows another one. */
  onChoose(conversation: Ref | null): void
}

const { id, api, services, conversation, onChoose }: Props = $props()
const { talks, drafts } = untrack(() => services)

let root = $state<HTMLElement>()
let top = $state<HTMLElement>()
let field = $state<HTMLTextAreaElement>()
let banner = $state<HTMLElement>()
let above = $state<HTMLElement>()

// What is known

let now = $state.raw<Watched<Conversation>>()
const which = $derived(draftOf(conversation))
$effect(() => {
  void which
  const ref = untrack(() => conversation)
  const mine = untrack(() => watched(api, (reader) => reader.read(ref) as Promise<Conversation>))
  now = mine
  return () => mine.close()
})
const talk = $derived.by(() => {
  const value = now?.value
  const { connection, id: wanted } = conversation
  return value?.ref.connection === connection && value.ref.id === wanted ? value : undefined
})
/** What a refusal said is true now, until the next look. */
let truer = $state.raw<{ of: string; seen: string | null; now: Partial<There> }>()
const there = $derived.by(() => {
  const read = talk?.there
  if (!read || truer?.of !== which || truer.seen !== read.seen) return read
  const can = new Set(read.can)
  if (truer.now.question) can.add('answer')
  return { ...read, ...truer.now, can: [...can] }
})

const me = Symbol('strip')
$effect(() => {
  services.open.set(me, conversation)
})
onDestroy(() => {
  services.open.delete(me)
  services.closed.delete(me)
})

const service = $derived(visibly(there?.service ?? conversation.connection))
const can = (change: ThereChange) => there?.can?.includes(change) ?? false
const question = $derived(there?.question ?? null)
/** Never one that the person can't read to its end here. */
const canAnswer = $derived(can('answer') && !question?.cut)
/** What the field sends. Nothing if it can't send. */
const mode = $derived(
  question && canAnswer
    ? 'answer'
    : !question && can('reply')
      ? there?.state === 'stopped' || there?.state === 'failed'
        ? 'wake'
        : 'reply'
      : undefined,
)
const isCancelled = $derived(there?.word === 'cancelled')

// While the field answers a question, or can’t be sent at all, a block in an answer puts nothing in.
$effect(() => {
  const why = question
    ? `${service} asks you something below. Answer that first.`
    : there && !mode
      ? `Nothing can be sent to ${service} for this now.`
      : undefined
  if (why) services.closed.set(me, { place: which, why })
  else services.closed.delete(me)
})

// The text

const draft = $derived(drafts.of(which))
const text = $derived(draft?.text ?? '')

// What was pressed before

/** The last press, which the journal keeps, so it is there after a reload too. */
const last = $derived<Pressed | undefined>(there?.presses.at(-1))
const unclear = $derived(
  last && !last.on_its_way && (last.result === 'unknown' || last.result === 'failed')
    ? last
    : undefined,
)
/** Words that may or may not have arrived. */
const unsent = $derived(
  unclear && (unclear.change === 'reply' || unclear.change === 'answer') ? unclear : undefined,
)
/** “Send” sends the same again, with the same key, if the field says exactly that. */
const isAgain = $derived(
  unsent !== undefined &&
    text === unsent.text &&
    // Other words under the same id are another question.
    (unsent.change === 'answer'
      ? unsent.question === question?.id &&
        (unsent.question_text ?? question?.text) === question?.text
      : !question),
)
const cancelAsked = $derived(
  !isCancelled &&
    (there?.presses.some((one) => one.change === 'cancel' && one.result === 'done') ?? false),
)

// One press at a time

let sending = $state.raw<{ of: string; what: ThereChange }>()
const isSending = $derived(sending?.of === which)
let said = $state.raw<{ of: string; key: string; text: string; isBad: boolean }>()
/** A later look can show that a press arrived although it wasn’t clear at first. */
const hasArrived = (key: string | undefined) =>
  there?.presses.some((one) => one.key === key && !one.on_its_way && one.result === 'done') ?? false
const outcome = $derived(
  said?.of === which && !(said.isBad && hasArrived(said.key)) ? said : undefined,
)
// What is in the field arrived, so nothing may send it a second time. The key says that it is the
// very text that was sent: one that was typed since has another one.
$effect(() => {
  const now = drafts.of(which)
  const own = there?.presses.find((one) => one.key === now?.key)
  if (now && own?.text === now.text && hasArrived(own.key)) drafts.sent(which, now.text)
})
/** The conversation whose cancel is open, with the list that the person looks at. */
let cancelling = $state<string>()
const isCancelling = $derived(cancelling === which && can('cancel') && !cancelAsked)
const open = $derived(there?.open ?? [])
const also = $derived(there?.also ?? [])
const wordOfOpen = (one: { title?: string; id: string; role?: string; word?: string }) =>
  [visibly(one.title ?? one.id), one.role && visibly(one.role), one.word && visibly(one.word)]
    .filter(Boolean)
    .join(' · ')

// Pressing something never does something else than what it said. See `guard.svelte.ts`.

const guard = createGuard(
  () => root,
  () => top,
)
const bottomOf = (element: HTMLElement | undefined) => {
  const { right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return `${Math.round(right)} ${Math.round(bottom)}`
}
const placeOf = (element: HTMLElement | undefined) => {
  const { left, top, right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
}
const sends = guard.steady(() => bottomOf(root))
const wakes = guard.steady(() => bottomOf(root))
/** The suggested answers, and what is in what scrolls. */
const picks = guard.steady(() => placeOf(above))
const cancels = guard.steady(() => placeOf(above))
const opens = guard.steady(() => placeOf(banner))
// The buttons of the row move into each other’s place, so each waits when any of them changes.
const rowSign = $derived(
  JSON.stringify([which, there?.server, there?.container, mode, can('wake'), isAgain]),
)
/** Another question can come under the same id. */
const sendSign = $derived(JSON.stringify([rowSign, question?.id, question?.text, question?.options]))
const wakeSign = $derived(JSON.stringify([rowSign, unclear?.key]))
const pickSign = $derived(
  JSON.stringify([which, question, canAnswer, cancelAsked, isCancelling]),
)
const cancelSign = $derived(
  JSON.stringify([which, isCancelling, open.map(wordOfOpen), also.map(wordOfOpen)]),
)
const openSign = $derived(JSON.stringify([which, can('cancel'), cancelAsked]))
$effect(() => {
  void sendSign
  sends.touch()
})
$effect(() => {
  if (drafts.taken[which]) sends.touch()
})
$effect(() => {
  // When the person changes the text, it is theirs, and nothing has to wait.
  if (draft?.from !== undefined) sends.touch()
})
$effect(() => {
  void wakeSign
  wakes.touch()
})
$effect(() => {
  void pickSign
  picks.touch()
})
$effect(() => {
  void cancelSign
  cancels.touch()
})
$effect(() => {
  void openSign
  opens.touch()
})
$effect(() => {
  if (!root || !above) return
  // What appears around them moves them.
  const resized = new ResizeObserver(() => {
    picks.touch()
    cancels.touch()
    opens.touch()
  })
  for (const part of [above, ...above.children]) resized.observe(part)
  return () => resized.disconnect()
})

function focusField() {
  if (!field || document.activeElement === field) return
  field.focus()
  guard.keyboard.brought(field, performance.now())
}

// Sending

/** What a person has to know about how it ended. A plain success says nothing. */
function reasonOf(press: Press, result: Exclude<Pressing, { result: 'asks' }>) {
  const reason = result.reason ? visibly(result.reason) : ''
  if (result.result === 'done') return reason
  if (result.result === 'unknown') {
    const what = press.text === undefined ? 'it' : 'your message'
    return `Nobody knows whether ${what} arrived. ${reason}`.trim()
  }
  const wait = result.wait ? ` Try again in ${result.wait} seconds.` : ''
  if (result.result === 'failed') return `Nothing was sent. ${reason}`.trim() + wait
  return `${reason || `${service} refused it.`}${wait}`
}

async function deliver(press: Press) {
  const mine = which
  const seen = talk?.there?.seen ?? null
  sending = { of: mine, what: press.change }
  said = undefined
  const result = await talks.press(conversation.connection, press)
  sending = undefined
  if (result.result === 'asks') {
    const text = `Nothing was sent. “${service}” has to be allowed as it is now: open Connections in Tools.`
    said = { of: mine, key: press.key, text, isBad: true }
    return
  }
  const reason = reasonOf(press, result)
  const isBad = result.result !== 'done'
  said = reason ? { of: mine, key: press.key, text: reason, isBad } : undefined
  if (result.result === 'done') {
    if (press.text !== undefined) drafts.sent(mine, press.text)
    if (press.change === 'cancel') cancelling = undefined
  } else if (result.result === 'refused') {
    // The next press is another one, about what there is now.
    drafts.renew(mine)
    if (result.now) truer = { of: mine, seen, now: result.now }
  }
}

/** A key that the journal has already is one that was used. */
function keyOfDraft() {
  if (there?.presses.some(({ key }) => key === drafts.of(which)?.key)) drafts.renew(which)
  return drafts.of(which)?.key ?? crypto.randomUUID()
}

const again = (one: Pressed): Press => ({
  key: one.key,
  change: one.change,
  id: conversation.id,
  ...(one.text !== undefined && { text: one.text }),
  ...(one.question !== undefined && { question: one.question }),
  ...(one.question_text !== undefined && { question_text: one.question_text }),
  ...(one.open !== undefined && { open: one.open }),
  again: true,
})

function send(event: Event) {
  if (isSending || !mode || !sends.allows(event)) return
  if (isAgain && unsent) return void deliver(again(unsent))
  if (!text.trim()) return focusField()
  const change = mode === 'answer' ? 'answer' : 'reply'
  const asked =
    change === 'answer' && question ? { question: question.id, question_text: question.text } : {}
  void deliver({ key: keyOfDraft(), change, id: conversation.id, text, ...asked })
}

function wake(event: MouseEvent) {
  if (isSending || !wakes.allows(event)) return
  if (unclear?.change === 'wake') return void deliver(again(unclear))
  void deliver({ key: crypto.randomUUID(), change: 'wake', id: conversation.id })
}

async function openCancel(event: MouseEvent) {
  if (!opens.allows(event)) return
  cancelling = isCancelling ? undefined : which
  await tick()
  above?.scrollTo(0, 0)
}

function cancel(event: MouseEvent) {
  if (isSending || !cancels.allows(event)) return
  const ids = open.map(({ id }) => id)
  const same = unclear?.change === 'cancel' && `${unclear.open}` === `${ids}`
  if (unclear && same) return void deliver(again(unclear))
  void deliver({ key: crypto.randomUUID(), change: 'cancel', id: conversation.id, open: ids })
}

function pick(event: MouseEvent, option: string) {
  if (!picks.allows(event)) return
  const mine = drafts.of(which)?.text ?? ''
  const isSuggested = mine === '' || (question?.options ?? []).includes(mine)
  drafts.write(which, isSuggested ? option : `${mine}\n${option}`)
  focusField()
}

function onkeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return
  event.preventDefault()
  if (!event.repeat) send(event)
}

/** Where something can be sent, it says where to. */
const isSendable = $derived(Boolean(mode) || can('wake') || can('cancel'))
let isWhole = $state(false)
/** How copying the instruction about blocks went. */
let copied = $state('')
const agentBlocks = untrack(() => api.agentBlocks)
let isExplained = $state(false)

const label = $derived(
  isAgain
    ? 'Send again'
    : mode === 'answer'
      ? 'Send answer'
      : mode === 'wake'
        ? 'Send and wake'
        : `Send to ${service}`,
)
/** Why the field, or a part of what it does, is missing. */
const why = $derived.by(() => {
  if (!there || mode) return undefined
  if (there.token) return visibly(there.token)
  if (there.what && there.what !== 'foreman') return undefined
  const { cannot = {} } = there
  const reason = question ? cannot.answer : cannot.reply
  return reason ? visibly(reason) : `${service} doesn’t take a message for it now.`
})
/** As on this computer: the line about the keys stands where the state was, so nothing moves. */
const givesWay = $derived(
  guard.fromTool && guard.movedAt !== undefined && !question && there?.state === 'waiting',
)
const announced = $derived(question ? `${service} asks you something.` : '')
</script>

<svelte:window onblur={guard.onblur} />

<section
  class="strip"
  bind:this={root}
  aria-label="Write to {service}"
  data-goes-on={(!guard.fromTool && !question) || undefined}
  data-types-on={(!guard.fromTool && !question) || undefined}
  data-is-free={!question || undefined}
  onpointerdowncapture={guard.pointed}
  onkeydowncapture={guard.keyboard.touch}
  onfocusin={guard.cameIn}
  {@attach guard.listen}
>
  <p class="words" role="status">{announced}</p>
  <p class="words" role="status">{guard.refusal}</p>
  <div class="head" bind:this={banner}>
    <!-- The first that `Tab` reaches. No key does anything here. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- biome-ignore lint/a11y/useSemanticElements: it isn’t a set of form fields -->
    <div
      class="top"
      role="group"
      aria-label="State of the conversation"
      tabindex="0"
      bind:this={top}
      {@attach guard.enters}
    >
      <p class={['small', 'status', givesWay && 'words']} role="status">
        {#if there}
          {stateOfThere(there, cancelAsked)}
        {:else}
          {now?.problem
            ? visibly(now.problem instanceof Refusal ? now.problem.message : String(now.problem))
            : 'Loading…'}
        {/if}
      </p>
      {#if guard.fromTool}
        <p class={['small', 'keys', guard.movedAt === undefined && 'idle', !givesWay && 'later']}>
          {#if guard.movedAt !== undefined}
            <span class="aside">Keys are here, not in the tool.</span>
          {/if}
          <button
            class="here"
            tabindex="-1"
            onclick={(event) => {
              top?.focus()
              guard.here()
              event.stopPropagation()
            }}
          >
            Press Enter to use the keys here
          </button>
        </p>
      {/if}
    </div>
    {#if can('cancel') && !cancelAsked}
      <button
        class="opens small"
        aria-expanded={isCancelling}
        aria-disabled={!opens.ready}
        onclick={openCancel}
      >
        Cancel run…
      </button>
    {/if}
  </div>

  {#if there?.wait_until}
    <div class="lost small">
      <p role="status">
        {service} asked Flab to wait until {since(there.wait_until)}.
        {there.seen ? `You see the state of ${since(there.seen)}.` : 'Nothing could be read yet.'}
      </p>
    </div>
  {:else if there?.problem}
    <div class="lost small">
      <p role="status">
        {there.seen
          ? `No connection since ${since(there.seen)}. You see the last state.`
          : 'No connection. Nothing could be read yet.'}
      </p>
      <button aria-expanded={isExplained} onclick={() => (isExplained = !isExplained)}>
        Details
      </button>
      {#if isExplained}
        <p class="technical">{visibly(`${there.problem.problem} ${there.problem.todo}`)}</p>
      {/if}
    </div>
  {/if}

  <!-- Where it goes is there whenever something can be sent there. -->
  {#if isSendable}
    <div class="banner small">
      <p id="{id}-where" class={[isWhole && 'whole']} title={visibly(there?.server ?? '')}>
        <span aria-hidden="true">☁</span>
        <strong>To {service}</strong>
        {#if there?.container}· {visibly(there.container)}{/if}
        {#if there?.name}· {visibly(there.name)}{/if}
        {#if isWhole}· {visibly(there?.server ?? '')}{/if}
        <span class="words">, which runs there and not on this computer</span>
      </p>
      <button
        aria-label="Where it goes"
        aria-expanded={isWhole}
        onclick={() => {
          isWhole = !isWhole
          copied = ''
        }}
      >
        …
      </button>
    </div>
    <!-- For the foreman there, which Flab can't tell itself. -->
    {#if isWhole && agentBlocks}
      <p class="small blocks">
        <button onclick={async () => (copied = await copyInstruction(agentBlocks))}>
          Copy the instruction about blocks
        </button>
        <span class="quiet">for the <code>prompt</code> of its routine</span>
        <span role="status">{copied}</span>
      </p>
    {/if}
  {/if}

  <div class="above" bind:this={above}>
    {#if isCancelling}
      <section class="box cancel" aria-labelledby="{id}-cancel">
        <h2 id="{id}-cancel">Cancel this run on {service}?</h2>
        <p>This is final. It can’t be woken or written to again.</p>
        {#if open.length + also.length === 0}
          <p>Nothing else is open under it.</p>
        {:else}
          <p>These are cancelled with it:</p>
          <ul>
            {#each open as one (one.id)}
              <li>{wordOfOpen(one)}</li>
            {/each}
            {#each also as one (one.id)}
              <li>{wordOfOpen(one)} <span class="quiet">· routine run</span></li>
            {/each}
          </ul>
          <p class="small quiet">
            A routine run that started since this list was read is cancelled too.
          </p>
        {/if}
        <div class="row">
          <button
            class="danger"
            aria-disabled={!cancels.ready || isSending}
            onclick={cancel}
          >
            Cancel run
          </button>
          <button
            onclick={() => {
              cancelling = undefined
            }}
          >
            Keep it running
          </button>
        </div>
      </section>
    {/if}

    {#if cancelAsked}
      <p class="box">
        Asked to cancel. {service} hasn’t said yet that it is cancelled.
      </p>
    {/if}

    {#if question && !isCancelling}
      <article class="box asks" aria-labelledby="{id}-asks">
        <p id="{id}-asks" class="small"><strong>{service} asks</strong></p>
        <p class="question">{visibly(question.text)}</p>
        {#if question.about?.title || question.about?.text}
          <details class="small">
            <summary>About {visibly(question.about.title ?? 'a worker')}</summary>
            <p class="about">{visibly(question.about.text ?? '')}</p>
          </details>
        {/if}
        {#if question.cut}
          <p class="small attention">
            This question is cut here. Read the rest on {service}, and answer it there.
          </p>
        {/if}
        {#if question.left_out}
          <p class="small quiet">
            {question.left_out} of the suggested answers aren’t shown here. {service} has all of them.
          </p>
        {/if}
        {#if question.options?.length && canAnswer}
          <div class="row">
            {#each question.options as option, at (at)}
              <button aria-disabled={!picks.ready} onclick={(event) => pick(event, option)}>
                {visibly(option)}
              </button>
            {/each}
          </div>
        {/if}
      </article>
    {/if}

    {#if there?.why}<p class="box">{visibly(there.why)}</p>{/if}
    {#if there?.hold}<p class="box">{visibly(there.hold)}</p>{/if}
    {#each there?.notes ?? [] as note, at (at)}
      <p class="small quiet">{visibly(note)}</p>
    {/each}
    {#if there?.what && there.what !== 'foreman'}
      <p class="box">
        <!-- A runner counts as a task, and has no answer. -->
        {there.what === 'worker' ? 'This is what a worker answered. ' : ''}Flab can’t write to it.
        {#if there.parent}
          <button
            onclick={() =>
              onChoose({
                connection: conversation.connection,
                kind: 'flab/conversation',
                id: there.parent as string,
              })}
          >
            Open its foreman
          </button>
        {/if}
      </p>
    {/if}
  </div>

  <!-- While somebody decides about a cancel, the field is out of the way. -->
  <div class="below" hidden={isCancelling}>
    {#if draft?.from}
      <p class="small quiet">From {draft.from.replace(/^The /, 'the ')}</p>
    {/if}
    {#if drafts.lost}
      <p class="small attention" role="alert">
        This browser doesn’t keep what you write. It’s gone when you close this page.
      </p>
    {/if}
    {#if outcome}
      <p class={outcome.isBad ? 'attention' : 'small'} role="alert">{outcome.text}</p>
    {:else if unclear}
      <p class="attention" role="alert">
        {#if unclear.result === 'failed'}
          Nothing was sent.
        {:else}
          Nobody knows whether {unclear.text === undefined ? `the ${unclear.change}` : 'your message'}
          arrived.
        {/if}
        {visibly(unclear.reason ?? '')}
      </p>
    {/if}
    {#if unsent && !isAgain && unsent.text}
      <p class="small quiet earlier">That one said: “{visibly(unsent.text)}”</p>
    {/if}
    {#if why}<p class="small why">{why}</p>{/if}
    {#if mode === 'reply' || mode === 'wake'}
      <GoalPaste
        {api}
        {conversation}
        onPut={(words) => {
          const mine = drafts.of(which)?.text ?? ''
          drafts.write(which, mine ? `${mine}\n\n${words}` : words)
          focusField()
        }}
      />
    {/if}
    <div class="field">
      {#if mode || text}
        <textarea
          {id}
          data-draft={which}
          bind:this={field}
          rows="1"
          aria-label={mode === 'answer' ? `Your answer, to ${service}` : `Message to ${service}`}
          aria-describedby="{id}-where {id}-hint"
          placeholder={mode === 'answer' ? 'Your answer…' : 'Your message…'}
          enterkeyhint="send"
          value={text}
          oninput={(event) => {
            drafts.write(which, event.currentTarget.value)
            if (outcome) said = undefined
          }}
          {onkeydown}
        ></textarea>
      {/if}
      <div class="buttons">
        {#if can('wake')}
          <button aria-disabled={!wakes.ready || isSending} onclick={wake}>
            {unclear?.change === 'wake' ? 'Send again' : 'Wake again'}
          </button>
        {/if}
        {#if mode}
          <button
            class="main"
            aria-disabled={isSending || !sends.ready || (!text.trim() && !isAgain)}
            onclick={send}
          >
            {label}
          </button>
        {/if}
      </div>
    </div>
    <p id="{id}-hint" class="small quiet">
      {#if isSending}
        Sending to {service}…
      {:else if mode || can('wake')}
        Starts a turn there and uses your runner time.
      {:else if text}
        What you wrote is kept here.
      {/if}
    </p>
  </div>
</section>

<style>
  .strip {
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    max-height: 80%;
    /* Not the line of the strip of this computer. */
    border-top: 2px dashed var(--flab-selected-text);
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: 0 20px;
    padding: 6px var(--flab-space-frame) 0;
  }

  .top {
    flex: 0 1 auto;
    min-width: 0;
    max-width: var(--flab-reading-width);
    overflow-wrap: anywhere;
  }

  .status {
    font-weight: 600;
  }

  .earlier {
    max-height: 6em;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .lost {
    flex: none;
    margin: 0 var(--flab-space-frame);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .lost p {
    display: inline;
  }

  .lost button {
    display: inline;
    min-height: 0;
    padding: 0 4px;
    background: none;
    color: inherit;
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .lost .technical {
    display: block;
    max-height: 4.5em;
    overflow-y: auto;
    color: var(--flab-text-quiet);
  }

  .here {
    min-height: 44px;
    margin-block: -12px;
    padding: 0;
    background: none;
    color: inherit;
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .banner {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    margin: 6px var(--flab-space-frame) 0;
    padding: 0 4px 0 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .banner p {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    padding-block: 4px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .banner p.whole {
    overflow-wrap: anywhere;
    white-space: normal;
  }

  .banner button {
    flex: none;
    min-width: 44px;
    min-height: 32px;
    padding: 0;
    background: none;
    color: inherit;
  }

  .opens {
    flex: none;
    margin-block: -8px;
    outline-offset: -4px;
    padding: 0 4px;
    background: none;
    color: var(--flab-selected-text);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .blocks {
    flex: none;
    margin: 0 var(--flab-space-frame);
  }

  .blocks button {
    min-height: 44px;
    padding: 0;
    background: none;
    color: var(--flab-selected-text);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .blocks code {
    font-family: var(--flab-type-code);
  }

  .above {
    display: grid;
    flex: 0 1 auto;
    align-content: start;
    gap: 8px;
    min-height: 0;
    padding: 8px var(--flab-space-frame) 0;
    overflow-y: auto;
    /* What appears here must not pull something else under a finger. */
    overflow-anchor: none;
    overflow-wrap: anywhere;
  }

  .above:not(:has(*)) {
    display: none;
  }

  .box {
    display: grid;
    gap: 6px;
    min-width: 0;
    padding: 8px 14px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .asks {
    border: 2px solid var(--flab-attention-text);
  }

  .cancel {
    border: 2px solid var(--flab-bad-text);
  }

  h2 {
    font-size: inherit;
  }

  ul {
    padding-left: 20px;
    list-style: disc;
  }

  .question,
  .about {
    white-space: pre-wrap;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .row button {
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  .danger {
    background: var(--flab-bad-fill);
    color: var(--flab-bad-text);
    border: 1px solid var(--flab-bad-text);
  }

  .below[hidden] {
    display: none;
  }

  .below {
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    min-width: 0;
    padding: 8px var(--flab-space-frame) 10px;
    overflow-wrap: anywhere;
  }

  .field {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: flex-end;
    gap: 8px;
  }

  .field:not(:has(*, textarea)),
  .field:has(.buttons:empty):not(:has(textarea)) {
    display: none;
  }

  textarea {
    flex: 1 1 220px;
    min-width: 0;
    min-height: 44px;
    max-height: min(200px, 30dvh);
    padding: 10px 14px;
    border: 1px dashed var(--flab-selected-text);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    field-sizing: content;
    resize: none;
  }

  textarea::placeholder {
    color: var(--flab-text-quiet);
    opacity: 1;
  }

  .buttons {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  .attention {
    padding: 6px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .why {
    padding: 6px 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  /*
   * A press in a tool takes the keyboard from here as soon as it begins. A line that comes with that
   * would make the tool lower, and what is pressed would move away before the press ends. So such a
   * line takes its room a moment later. One that stands where another stood takes none.
   */
  .keys.later {
    animation: after-the-press 0s 1s backwards;
  }

  @keyframes after-the-press {
    from {
      max-height: 0;
      margin: 0;
      overflow: hidden;
      visibility: hidden;
    }
  }

  /* On a phone the line with the keys has room for one thing, and a screen reader gets both. */
  @media (width < 760px) {
    .aside {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  @media (pointer: coarse) {
    .top:not(:focus-within) .keys.idle {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }

  @media (width < 760px) {
    /* Smaller, and a phone makes the whole page larger when somebody writes. */
    textarea {
      font-size: 16px;
    }

    /* One row for the field and its button, so that what was said keeps its room. */
    .field textarea {
      flex-basis: 130px;
    }

    .row button {
      padding-inline: 12px;
    }

    .above {
      gap: 6px;
      padding-top: 6px;
    }
  }

  @media (width < 760px) {
    .strip {
      max-height: 72%;
    }
  }

  @media (height < 560px) {
    .strip {
      max-height: 88%;
    }
  }
</style>
