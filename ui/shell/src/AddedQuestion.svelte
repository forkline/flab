<!--
  The one question before anything of somebody else counts. First what it can do on this computer,
  then what it reads and changes, then the rest. The words in it that somebody else chose are only
  ever text: no link, no HTML, and nothing hidden.
-->
<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import type { AddedExtension, AddedQuestion, Starts } from './added.ts'
import ProblemList from './ProblemList.svelte'
import { quoted, visibly } from './visibly.ts'

interface Props {
  question: AddedQuestion
  /** It's another question than the one that they just said yes to. */
  isNew: boolean
  busy: string | undefined
  onYes(): void
  onNo(): void
}

const { question, isNew, busy, onYes, onNo }: Props = $props()

const of = $derived(question.of)
const verb = $derived(question.again.do)
const isUpdate = $derived(verb === 'update' || (of.length > 0 && of.every((one) => one.before)))
const names = $derived(
  of.length > 1 ? `${of.length} extensions` : visibly(of[0]?.name ?? name() ?? 'them'),
)
function name() {
  return 'name' in question.again ? question.again.name : undefined
}
const title = $derived(
  verb === 'remove'
    ? `Remove ${names}?`
    : verb === 'mine'
      ? `Copy ${names} into your Flab repository?`
      : isUpdate
        ? `Use the new version of ${names}?`
        : `Add ${names}?`,
)
const yes = $derived(
  verb === 'remove' ? 'Remove' : verb === 'mine' ? 'Copy' : isUpdate ? 'Use it' : 'Add',
)
const programs = $derived(of.filter((one) => one.runs_programs))

/** On one line, so that nothing in it can begin a line that looks like Flab's. */
const line = (text: string) =>
  visibly(text.replace(/[\n\t]/g, (c) => (c === '\n' ? '⟨000A⟩' : '⟨0009⟩')))

const commandsOf = (one: AddedExtension) =>
  one.parts.flatMap((part) => part.commands.map((command) => ({ part, command })))

function more(command: Starts) {
  const said: string[] = []
  if (command.chooses) said.push('The extension chooses what this program is told to do.')
  if (command.values.length) said.push(`It puts in: ${command.values.join(', ')}.`)
  if (command.files.length) said.push(`It uses its files: ${command.files.join(', ')}.`)
  if (command.environment.length)
    said.push(`It gets the variables: ${command.environment.join(', ')}.`)
  if (command.follows) said.push('It goes on until you close the tool.')
  else if (command.seconds !== undefined) said.push(`At most ${command.seconds} seconds.`)
  return line(said.join(' '))
}

function showDiff(text: string, label: string, files = true) {
  return (place: HTMLElement) => {
    // It is agreed to, so no line is cut or left for later.
    const block = diff(place, { label, files, whole: true })
    block.show(visibly(text))
    return () => block.remove()
  }
}

/** The start of the question has the keyboard, and never a button that says yes. */
function hear(heading: HTMLElement) {
  heading.focus({ preventScroll: true })
  heading.scrollIntoView({ block: 'start' })
}
</script>

<section class="question" aria-labelledby="added-title">
  {#key question.agree}
    <h3 id="added-title" tabindex="-1" {@attach hear}>{title}</h3>
  {/key}
  {#if isNew}
    <p class="changed" role="status">
      Something changed meanwhile, so nothing happened. This is the question now.
    </p>
  {/if}
  {#if programs.length > 0 && of.length > 1}
    <p class="can">
      <strong>
        {programs.map((one) => line(one.name)).join(', ')} can do whatever you can on this computer.
      </strong>
    </p>
  {/if}

  {#each of as one (one.name)}
    <article aria-label={line(one.name)}>
      {#if of.length > 1}<h4>{line(one.name)}</h4>{/if}
      <p>
        From <code>{line(one.from)}</code>{#if one.tag}, tag <code>{line(one.tag)}</code>{/if},
        {one.here ? 'content' : 'commit'} <code>{line(one.commit)}</code>
      </p>

      {#if one.before}
        {#if one.before.asks_again.length > 0}
          <h5>The new version can do more</h5>
          <ul>
            {#each one.before.asks_again as words}<li>{line(words)}</li>{/each}
          </ul>
        {:else}
          <p><strong>The new version can do nothing that the one you have couldn’t.</strong></p>
        {/if}
      {/if}

      {#if one.before?.runs_other.length}
        <p>
          These commands start something else now, because their files changed:
          {one.before.runs_other.map(line).join(', ')}
        </p>
      {/if}

      <div class={['computer', one.runs_programs && 'can']}>
        <p>
          <strong>
            {one.runs_programs
              ? 'It can do whatever you can on this computer.'
              : 'It runs no commands.'}
          </strong>
        </p>
        {#each commandsOf(one) as { part, command }}
          <p>{quoted(line(part.title))} runs <span class="quiet">({line(command.name)})</span></p>
          <pre>{visibly(command.text)}</pre>
          <p class="quiet">{more(command)}</p>
        {/each}
        {#each one.says as words}<p>{line(words)}</p>{/each}
      </div>

      {#if one.before?.diff}
        <h5>What changes in its files</h5>
        <div class="changes" {@attach showDiff(one.before.diff, `What changes in ${line(one.name)}`)}></div>
      {/if}

      <h5>What it reads and changes</h5>
      <ul class="parts">
        {#each one.parts as part (`${part.kind} ${part.name}`)}
          <li>
            <p>
              <strong>{quoted(line(part.title))}</strong>
              <span class="quiet">{part.kind} <code>{line(part.name)}</code></span>
            </p>
            <dl>
              {#each [['Reads', part.reads], ['Changes', part.changes], ['Talks to', part.reaches]] as const as [label, things] (label)}
                {#if things.length > 0 || label !== 'Talks to'}
                  <dt>{label}</dt>
                  <dd>
                    {#each things as thing}<div>{line(thing)}</div>{:else}Nothing{/each}
                  </dd>
                {/if}
              {/each}
            </dl>
            {#each part.says as words}<p>{line(words)}</p>{/each}
          </li>
        {/each}
      </ul>

      <details>
        <summary>What it offers to other tools, what stays out, and its files</summary>
        {#each one.parts.filter((part) => part.adds.length > 0) as part (`${part.kind} ${part.name}`)}
          <p>{quoted(line(part.title))} offers: {line(part.adds.join(', '))}</p>
        {/each}
        {#each one.not_added as left}
          <p>Not added: <code>{line(left.path)}</code>, {left.what}. The reason: {left.why}.</p>
        {/each}
        {#each one.left_out as [path, what]}
          <p>Left out: <code>{line(path)}</code>, because it is {what}.</p>
        {/each}
        <p>To read its files: <code>{line(one.folder)}</code></p>
      </details>
    </article>
  {/each}

  {#if question.broken?.length}
    <h4>These can’t be used as they are, and stay as they are</h4>
    {#each question.broken as broken (broken.name)}
      <p><code>{line(broken.name)}</code> from <code>{line(broken.from)}</code></p>
      <ProblemList problems={broken.problems} />
    {/each}
  {/if}

  {#if question.plan}
    {const plan = $derived(question.plan)}
    <h4>{plan.commit ? 'What Flab writes into your Flab repository' : 'What Flab writes on this computer'}</h4>
    <p>
      {#if plan.commit}One commit, {quoted(line(plan.commit))}, in{:else}A change in{/if}
      <code>{line(plan.folder)}</code>
    </p>
    {#each plan.notes as note}<p class="note">{line(note)}</p>{/each}
    {#key question.agree}
      <div class="changes" {@attach showDiff(plan.diff, 'What Flab writes', plan.files.length > 1)}></div>
    {/key}
  {/if}

  <p class="quiet" role="status">{busy ?? ''}</p>
  <div class="buttons">
    <button onclick={onNo}>Not now</button>
    <button class="yes" aria-disabled={!!busy} onclick={onYes}>{yes}</button>
  </div>
</section>

<style>
  .question,
  article {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  article {
    padding-top: 12px;
    border-top: var(--flab-shape-border) solid var(--flab-line);
  }

  h3,
  h4,
  h5 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
  }

  h3 {
    font-size: 1.25em;
    outline: none;
  }

  h5 {
    margin-top: 6px;
  }

  .computer {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    padding: 12px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .can,
  .changed,
  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .can .quiet {
    color: inherit;
  }

  pre {
    margin: 0;
    padding: 8px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    color: var(--flab-text);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  ul {
    margin: 0;
    padding-left: 20px;
  }

  .parts {
    display: grid;
    gap: 12px;
    padding: 0;
    list-style: none;
  }

  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 2px 12px;
    margin: 4px 0 0;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    min-width: 0;
    margin: 0;
  }

  summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }

  .changes {
    min-width: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (max-width: 480px) {
    dl {
      grid-template-columns: minmax(0, 1fr);
      gap: 0;
    }

    dd {
      margin-bottom: 6px;
    }
  }
</style>
