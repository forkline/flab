<script lang="ts">
import type { Product, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import ModelField from '../form/ModelField.svelte'
import { ModelsOf } from '../form/models.svelte.ts'
import type { Ready } from '../ready.ts'
import { engineTitle } from '../setup/todos.ts'
import { visibly } from '../visibly.ts'
import Starts from './Starts.svelte'
import { FLAB } from './set-up.ts'
import type { PlaceType, Wish } from './wish.svelte.ts'
import { checkOf, engineWords, lastModeOf, sizeOf } from './words.ts'
import '../form/form.css'

interface Props {
  id: string
  wish: Wish
  /** Who knows the models of the engines, if anybody does. */
  ready: Ready | undefined
  products: Product[]
  product: string
  onProduct(name: string): void
  /** “Look at this repository with me” was pressed. */
  onLook(): void
  /** What Flab has to say about that, if it couldn’t do it. */
  looked: string
  /** To where Flab is set up, if it has such a page. */
  onSetUp: (() => void) | undefined
  /** The work item that it will work on. */
  workOn: Work | undefined
  onDropWorkOn(): void
}

const {
  id,
  wish,
  ready,
  products,
  product,
  onProduct,
  onLook,
  looked,
  onSetUp,
  workOn,
  onDropWorkOn,
}: Props = $props()

const where = $derived(wish.where)
const type = $derived(wish.type(product))
const inFlab = $derived(wish.chosen === FLAB)
/** What is known of the Flab repository, and not of the product before. */
const flab = $derived(inFlab && wish.looksAtFlab ? where : undefined)
const engines = $derived(wish.engines)
const about = $derived(wish.about[wish.engine])
const check = $derived(wish.checks[wish.engine])
$effect(() => wish.learn())
const models = untrack(() => ready && new ModelsOf(ready))
$effect(() => void untrack(() => models?.read()))
$effect(() => {
  if (about?.kind === 'claude' && !about.missing) wish.check(wish.engine)
})
const places = $derived<{ type: PlaceType; title: string; about: string }[]>([
  {
    type: 'copy',
    title: 'A private copy',
    about: 'Your files stay as they are. You can make a branch out of it later.',
  },
  {
    type: 'folder',
    title: 'My folder',
    about: `The engine changes your own files${where ? ` in ${visibly(where.folder)}` : ''}. Flab can’t take anything back.`,
  },
  { type: 'empty', title: 'An empty folder', about: 'It sees nothing of the product.' },
])
const stays = {
  link: 'a link, and it can lead out of the copy',
  repository: 'a repository of its own',
  name: 'its name isn’t readable text',
} as Record<string, string>
const count = $derived(where?.changed.length ?? 0)
const others = $derived(where?.in_folder ?? [])
</script>

{#snippet shared()}
  <p class="attention" role="status">
    {others.length === 1 ? 'Another conversation works' : 'Other conversations work'} in this folder
    already: {others.map(({ title }) => `“${visibly(title)}”`).join(', ')}. Flab can’t keep them apart.
  </p>
{/snippet}

<section aria-labelledby="{id}-title">
  <h3 id="{id}-title">New conversation</h3>
  {#if workOn}
    <p class="works-on">
      <span>It works on “{visibly(workOn.title)}”.</span>
      <button type="button" onclick={onDropWorkOn}>Not this one</button>
    </p>
  {/if}
  {#if wish.missing}
    <p class="attention" role="status">
      Flab can’t find <code>{visibly(wish.missing)}</code>, which starts the engine
      “{visibly(wish.engine)}”. Install it, or put another command for the engine into
      <code>engines</code> in settings.json. Then reload this page.
    </p>
    {#if onSetUp}<p><button type="button" onclick={onSetUp}>Open Setup</button></p>{/if}
  {/if}
  {#if about?.kind === 'claude' && check?.signed_in === false}
    <p class="attention" role="status">
      Claude Code isn’t signed in. Run <code>claude</code> in a terminal and sign in. Flab never
      touches your sign-in.
    </p>
  {/if}
  <div class="look">
    <button type="button" aria-describedby="{id}-look" onclick={onLook}>
      Look at this repository with me
    </button>
    <span id="{id}-look" class="small quiet">
      Writes a first message for you to read and send. It works in a private copy.
    </span>
    {#if looked}<p class="attention" role="status">{looked}</p>{/if}
  </div>
  <div class="row">
    <span class="pair">
      <label for="{id}-product">About</label>
      <select
        id="{id}-product"
        value={inFlab ? FLAB : product}
        onchange={(event) => onProduct(event.currentTarget.value)}
      >
        <option value="">No product</option>
        <option value={FLAB}>Your Flab repository</option>
        {#each products as { name } (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
    </span>
    {#if (where?.repositories.length ?? 0) > 1}
      <span class="pair">
        <label for="{id}-repository">Repository</label>
        <select
          id="{id}-repository"
          value={where?.repository}
          onchange={(event) => void wish.look(product, event.currentTarget.value)}
        >
          {#each where?.repositories ?? [] as name (name)}
            <option value={name}>{visibly(name)}</option>
          {/each}
        </select>
      </span>
    {/if}
    {#if engines.length > 1}
      <span class="pair">
        <label for="{id}-engine">Engine</label>
        <select id="{id}-engine" bind:value={wish.engine}>
          {#each engines as name (name)}
            <option value={name}>{visibly(name)}</option>
          {/each}
        </select>
      </span>
    {/if}
    {#if models && wish.engine && !wish.missing}
      {const known = $derived(models.of(wish.engine))}
      <div class="flab-pages model">
        <ModelField
          id="{id}-model"
          engine={engineTitle(wish.engine)}
          {known}
          value={wish.model}
          usual={known.list?.usual}
          onAsk={known.list && !known.list.at ? () => void models.ask(wish.engine) : undefined}
          onChange={(value) => (wish.model = value)}
        />
      </div>
    {/if}
  </div>
  {#if about}
    <p class="small">
      {#if about.last_mode}
        Last time:
        <span class={[about.last_mode.asks === 'never' && 'never']}>
          {lastModeOf(about.last_mode)}</span
        >
      {:else}
        What it asks first: shown once it starts
      {/if}
      {#if about.kind === 'claude' && check}
        · {checkOf(check)}
      {/if}
    </p>
  {/if}
  {#if inFlab}
    <p class="small">Change your factories, products and connections with an agent.</p>
    {#if wish.problem}
      <p class="attention" role="status">
        Flab can’t use your Flab repository: {visibly(wish.problem)}
      </p>
      {#if onSetUp}<p><button type="button" onclick={onSetUp}>Open Setup</button></p>{/if}
    {:else if flab}
      <p class="small attention" data-own-files>
        The engine changes your own files in {visibly(flab.folder)}{flab.branch
          ? `, on the branch ${visibly(flab.branch)}`
          : ''}. {count === 0
          ? 'Nothing there is uncommitted.'
          : count === 1
            ? 'A file there isn’t committed.'
            : `${count} files there aren’t committed.`} Flab can’t take anything back.
      </p>
      {#if others.length > 0}{@render shared()}{/if}
      {#if about?.kind === 'claude'}<Starts starts={flab.claude_starts} who="Claude Code" />{/if}
    {/if}
  {:else if product}
    {#if wish.problem}
      <p class="attention" role="status">
        Flab can’t look at the folder of this product: {visibly(wish.problem)}
      </p>
    {/if}
    <fieldset>
      <legend>Where it works</legend>
      {#each places as place (place.type)}
        {const isImpossible = $derived(place.type === 'copy' && where?.no_copy !== undefined)}
        <label class={['place', place.type === 'folder' && type === 'folder' && 'attention']}>
          <input
            type="radio"
            name="{id}-place"
            checked={type === place.type}
            disabled={isImpossible}
            onchange={() => wish.choose(place.type)}
          >
          <span>
            {place.title}
            {#if isImpossible}
              <span class="small about">Not possible: {visibly(where?.no_copy ?? '')}</span>
            {:else if type === place.type}
              <span class="small about">{place.about}</span>
            {/if}
          </span>
        </label>
      {/each}
    </fieldset>
    {#if type === 'folder' && others.length > 0}{@render shared()}{/if}
    {#if type === 'copy' && where && count > 0}
      <fieldset class="files">
        <legend>
          {count === 1 ? 'A file isn’t' : `${count} files aren’t`} committed. Tick what goes along.
        </legend>
        <ul>
          {#each where.changed as file, index (file.path)}
            <li>
              <label class="tick">
                <input
                  type="checkbox"
                  checked={wish.taken.has(file.path)}
                  disabled={file.stays !== undefined}
                  aria-describedby="{id}-file-{index}"
                  onchange={(event) =>
                    event.currentTarget.checked
                      ? wish.taken.add(file.path)
                      : wish.taken.delete(file.path)}
                >
                <span class="path">{visibly(file.path)}</span>
                <span id="{id}-file-{index}" class="small quiet">
                  {#if file.stays}
                    Stays here: {stays[file.stays] ?? visibly(file.stays)}
                  {:else}
                    {file.change === 'removed' ? 'removed' : `${file.change}, ${sizeOf(file.size)}`}
                  {/if}
                </span>
              </label>
            </li>
          {/each}
        </ul>
      </fieldset>
    {/if}
    {#if type === 'copy' && where && where.included.length > 0}
      <p class="small">
        These ignored files go along, because <code>.worktreeinclude</code> names them. They can be
        secrets: {where.included
          .map(({ path, size }) => `${visibly(path)} (${sizeOf(size)})`)
          .join(', ')}.
      </p>
    {/if}
    {#if about?.kind === 'claude' && type !== 'empty'}
      <Starts starts={where?.claude_starts} who="Claude Code" />
    {/if}
  {/if}
  <!-- What explains the choices comes after them, so that a low panel cuts that off and not them. -->
  <p class="small quiet">
    Write to an engine about a product or anything else. It can read, change files and run commands
    in the place that you choose here. Nothing starts before you send.
  </p>
  {#if about?.kind === 'claude'}
    <details class="small">
      <summary>How Claude Code differs</summary>
      <p>{engineWords('claude')}</p>
    </details>
  {:else}
    <p class="small quiet">
      {engineWords(about?.kind)}
      {#if about?.kind === 'opencode'}
        <a href="https://opencode.ai/docs/permissions" target="_blank" rel="noreferrer">
          How to set what it asks first
        </a>
      {/if}
    </p>
  {/if}
</section>

<style>
  section {
    display: grid;
    /* As narrow as the panel, and not as wide as the longest name of a product. */
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    min-width: 0;
  }

  .never {
    display: inline-block;
    padding: 0 6px;
    border: 1px solid currentColor;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-weight: 700;
  }

  a {
    display: inline-block;
    min-height: 44px;
    align-content: center;
    color: var(--flab-selected-text);
  }

  summary {
    padding: 8px 0;
    cursor: pointer;
  }

  h3 {
    margin: 0;
    font: inherit;
    font-weight: 650;
  }

  p,
  legend {
    overflow-wrap: anywhere;
  }

  .works-on {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
  }

  .works-on span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .look {
    display: grid;
    justify-items: start;
    gap: 4px;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
  }

  .pair {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  /* Its name is beside it here, as those of the others. */
  .model {
    flex: 1 1 260px;
    max-width: 420px;
    padding: 0;
  }

  .model :global(.field) {
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 6px 10px;
  }

  .model :global(.field > :not(label, input, [popover])) {
    grid-column: 2;
  }

  .row label,
  legend {
    padding: 0;
    font-weight: 600;
  }

  select {
    min-width: 0;
    max-width: 100%;
    min-height: 44px;
    padding: 0 10px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .place,
  .tick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    border-radius: var(--flab-shape-item);
  }

  .place {
    padding: 4px 8px;
  }

  .place > span,
  .path {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .about {
    display: block;
  }

  .place:not(.attention) .about {
    color: var(--flab-text-quiet);
  }

  .files ul {
    max-height: 180px;
    padding: 2px 8px;
    overflow-y: auto;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  p.attention {
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
  }

  .attention {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
