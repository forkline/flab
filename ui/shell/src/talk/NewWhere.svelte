<script lang="ts">
/** Below the field of a new conversation: what it is about, and where it works. */
import type { Product } from '@forkline/flab-tool'
import Icon from '../Icon.svelte'
import { exactly, visibly } from '../visibly.ts'
import FromBranch from './FromBranch.svelte'
import Popped from './Popped.svelte'
import Starts from './Starts.svelte'
import { FLAB } from './set-up.ts'
import { startsOf } from './starts.ts'
import type { PlaceType, Wish } from './wish.svelte.ts'
import { sizeOf } from './words.ts'

interface Props {
  id: string
  wish: Wish
  products: Product[]
  product: string
  closeOn: string
  refuses(event: Event): boolean
  onProduct(name: string): void
  onLook(): void
}

const {
  id,
  wish,
  products,
  product,
  closeOn,
  refuses,
  onProduct,
  onLook,
}: Props = $props()

const where = $derived(wish.at(wish.chosen === FLAB ? FLAB : product))
const type = $derived(wish.type(product))
const inFlab = $derived(wish.chosen === FLAB)
const repositories = $derived(wish.repositories(product))
const flab = $derived(inFlab ? where : undefined)
const about = $derived(wish.about[wish.engine])
const count = $derived(where?.changed.length ?? 0)
const left = $derived(count - wish.taken.size)
const folder = $derived(inFlab ? flab?.folder : type === 'folder' ? where?.folder : undefined)
const isOwn = $derived(inFlab || type === 'folder')

const files = (count: number) => (count === 1 ? '1 file' : `${count} files`)
const placeIs = $derived.by(() => {
  if (inFlab || type === 'folder') {
    const branch = inFlab && flab?.branch ? `, on ${visibly(flab.branch)}` : ''
    return folder
      ? `In your own folder, ${visibly(folder)}${branch}`
      : 'In your own folder'
  }
  if (type === 'empty') return 'In an empty folder'
  if (!type) return 'Choose where it works'
  if (left === 0 && count > 0) return `In a private copy, with ${files(count)} that you didn’t commit`
  if (wish.taken.size > 0) return `In a private copy, with ${wish.taken.size} of ${count} uncommitted files`
  return count > 0
    ? `In a private copy, without ${count} uncommitted ${count === 1 ? 'file' : 'files'}`
    : 'In a private copy'
})

const others = $derived(where?.in_folder ?? [])
const from = $derived(wish.from(product))
const preparing = $derived(wish.preparing(product))
const places = $derived<{ type: PlaceType; title: string; about: string }[]>([
  { type: 'copy', title: 'In a private copy', about: 'Your files stay as they are.' },
  {
    type: 'folder',
    title: 'In my own folder',
    about: [
      where && visibly(where.folder),
      others.length > 0 && `${others.map(({ title }) => `“${visibly(title)}”`).join(', ')} works there too`,
    ]
      .filter(Boolean)
      .join('. '),
  },
  { type: 'empty', title: 'In an empty folder', about: 'It sees nothing of the product.' },
])
const stays = {
  link: 'a link, and it can lead out of the copy',
  repository: 'a repository of its own',
  name: 'its name isn’t readable text',
  filter:
    'only the settings of the repository name the program that Git sends it through, and Flab doesn’t run that',
} as Record<string, string>
const subjects = $derived([
  ...products.map(({ name }) => ({ value: name, title: visibly(name), about: '' })),
  { value: '', title: 'No product', about: '' },
  {
    value: FLAB,
    title: 'Your Flab repository',
    about: 'Factories, products and connections',
  },
])
const chosen = $derived(inFlab ? FLAB : product)
const subject = $derived(subjects.find(({ value }) => value === chosen))
</script>

<div class="wheres">
  <Popped id="{id}-about" label="What it is about" about="About" chooses look="line" {closeOn} {refuses}>
    {#snippet words()}
      <Icon path={isOwn ? 'M3 6h6l2 3h10v10H3z' : 'M7 11V8a5 5 0 0110 0v3M5 11h14v9H5z'} />
      <span>{subject?.title ?? 'No product'}</span>
    {/snippet}
    {#snippet children(close)}
      <fieldset>
        <legend>What it is about</legend>
        {#each subjects as { value, title, about } (value)}
          <label class="pop-row">
            <span>{title}{#if about}<small>{about}</small>{/if}</span>
            <input
              type="radio"
              name="{id}-product"
              checked={value === chosen}
              onchange={() => onProduct(value)}
              onclick={(event) => {
                // An arrow key goes through them, and only a press has chosen. Once the list is
                // closed, the browser no longer says that the choice changed.
                if (event.detail === 0) return
                onProduct(value)
                close()
              }}
            >
          </label>
        {/each}
      </fieldset>
      {#if repositories.length > 1 && !inFlab}
        <fieldset>
          <legend>Repository</legend>
          {#each repositories as name (name)}
            <label class="pop-row">
              <span>{visibly(name)}</span>
              <input
                type="radio"
                name="{id}-repository"
                checked={wish.isRepository(name)}
                onchange={() => void wish.look(product, name)}
              >
            </label>
          {/each}
        </fieldset>
      {/if}
      <hr>
      <button
        type="button"
        class="pop-row"
        onclick={() => {
          close()
          onLook()
        }}
      >
        <span>
          Look at this repository with me
          <small>Writes a first message, for you to read and send</small>
        </span>
      </button>
    {/snippet}
  </Popped>
  <Popped
    id="{id}-place"
    label="Where it works"
    about="Where it works"
    chooses
    look="line"
    width={380}
    {closeOn}
    {refuses}
  >
    {#snippet words()}<span>{placeIs}</span>{/snippet}
    {#snippet children()}
      {#if inFlab}
        <h4>Where it works</h4>
        <p data-own-files>
          {#if flab}
            In your own files, {visibly(flab.folder)}{flab.branch
              ? `, on the branch ${visibly(flab.branch)}`
              : ''}. {count === 0
              ? 'Nothing there is uncommitted.'
              : count === 1
                ? 'A file there isn’t committed.'
                : `${count} files there aren’t committed.`}
          {:else}
            Flab is looking at your Flab repository.
          {/if}
        </p>
      {:else if product}
        <fieldset>
          <legend>Where it works</legend>
          {#each places as place (place.type)}
            {const isImpossible = $derived(place.type === 'copy' && where?.no_copy !== undefined)}
            <label class="pop-row">
              <span>
                {place.title}
                <small>
                  {isImpossible ? `Not possible: ${visibly(where?.no_copy ?? '')}` : place.about}
                </small>
              </span>
              <input
                type="radio"
                name="{id}-place"
                checked={type === place.type}
                disabled={isImpossible}
                onchange={() => wish.choose(product, place.type)}
              >
            </label>
          {/each}
        </fieldset>
        {#if type === 'copy' && from && count > 0}
          <p>
            Files that you didn’t commit go along only from
            {where?.branch ? visibly(where.branch) : 'the commit of your folder'}.
          </p>
        {:else if type === 'copy' && where && count > 0}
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
                    <span id="{id}-file-{index}" class="quiet">
                      {#if file.stays}
                        Stays here: {stays[file.stays] ?? visibly(file.stays)}
                      {:else}
                        {file.change === 'removed'
                          ? 'removed'
                          : `${file.change}, ${sizeOf(file.size)}`}
                      {/if}
                    </span>
                  </label>
                </li>
              {/each}
            </ul>
          </fieldset>
        {/if}
        {#if type === 'copy' && where && where.included.length > 0}
          <h4>Ignored files that go along</h4>
          <p>
            {where.included
              .map(({ path, size }) => `${visibly(path)} (${sizeOf(size)})`)
              .join(', ')}.
          </p>
        {/if}
        {#if preparing?.allowed}
          <h4>Before the agent begins, it runs</h4>
          <ol class="prepares">
            {#each preparing.commands as command, index (index)}
              <li><code>{exactly(command)}</code></li>
            {/each}
          </ol>
          <button type="button" class="pop-row" onclick={() => void wish.withdrawPreparing(product)}>
            <span>Don’t allow this any more</span>
          </button>
        {/if}
      {:else}
        <h4>Where it works</h4>
        <p>In an empty folder, because it is about no product.</p>
      {/if}
      {#if inFlab || (product && type !== 'empty')}
        <Starts found={startsOf(inFlab ? flab : where, about)} />
      {/if}
    {/snippet}
  </Popped>
  {#if type === 'copy' && product && !inFlab}
    <FromBranch {id} {wish} {product} {closeOn} {refuses} />
  {/if}
</div>

<style>
  .wheres {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 6px;
    min-width: 0;
    /* Its first word begins where the field does. */
    margin-left: -6px;
  }

  .pop-row > span,
  .path {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .prepares {
    margin: 0;
    padding: 0 10px 0 30px;
    overflow-wrap: anywhere;
  }

  .prepares code {
    white-space: pre-wrap;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .files ul {
    max-height: 180px;
    padding: 0 10px;
    overflow-y: auto;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 30px;
  }

  .tick > :last-child {
    margin-left: auto;
    text-align: right;
  }

  input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  @media (pointer: coarse) {
    .tick {
      min-height: 44px;
    }
  }
</style>
