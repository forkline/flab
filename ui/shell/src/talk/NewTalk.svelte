<script lang="ts">
/** What a person has to know or do before a new conversation can begin, above the field. */
import type { Work } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'
import PrepareAllow from './PrepareAllow.svelte'
import { FLAB } from './set-up.ts'
import type { Wish } from './wish.svelte.ts'

interface Props {
  wish: Wish
  product: string
  /** Nothing was ever said to an engine here. */
  isFirst: boolean
  /** Something is written already. */
  isWritten: boolean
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
  wish,
  product,
  isFirst,
  isWritten,
  onLook,
  looked,
  onSetUp,
  workOn,
  onDropWorkOn,
}: Props = $props()

const about = $derived(wish.about[wish.engine])
const check = $derived(wish.checks[wish.engine])
$effect(() => wish.learn())
$effect(() => {
  if (about && !about.missing) wish.check(wish.engine)
})
const inFlab = $derived(wish.chosen === FLAB)
const where = $derived(wish.at(product))
const preparing = $derived(wish.preparing(product))
const id = $props.id()
</script>

{#if isFirst && !isWritten && !workOn}
  <section class="hello" aria-labelledby="hello">
    <h3 id="hello">What should be done?</h3>
    <p>An agent works on it, in a copy of your files.</p>
    <button type="button" onclick={onLook}>
      {product ? `Look at ${visibly(product)} with me` : 'Look at a repository with me'}
    </button>
  </section>
{/if}
{#if looked}<p class="one" role="status"><span>{looked}</span></p>{/if}
{#if workOn}
  <div class="one">
    <p>It works on <b>{visibly(workOn.title)}</b></p>
    <button type="button" onclick={onDropWorkOn}>Not this one</button>
  </div>
{/if}
{#if wish.missing}
  <div class="one" role="status">
    <p>
      <b>Flab can’t find <code>{visibly(wish.missing)}</code>,</b> which starts
      {visibly(wish.engine)}. Install it, and reload this page.
    </p>
    {#if onSetUp}<button type="button" onclick={onSetUp}>Open Setup</button>{/if}
  </div>
{:else if check?.signed_in === false}
  <div class="one" role="status">
    <p>
      <b>{visibly(check.name)} isn’t signed in.</b> Run
      <code>{visibly(check.sign_in_with)}</code> in a terminal, and sign in there.
    </p>
    <button type="button" onclick={() => wish.check(wish.engine, true)}>Check again</button>
  </div>
{/if}
{#if wish.problem}
  <div class="one" role="status">
    <p>
      <b>Flab can’t {inFlab ? 'use your Flab repository' : 'look at the folder of this product'}:</b>
      {visibly(wish.problem)}
    </p>
    {#if inFlab && onSetUp}<button type="button" onclick={onSetUp}>Open Setup</button>{/if}
  </div>
{:else if product && where && !wish.type(product)}
  {#if wish.gone !== undefined}
    <p class="one" role="status">
      <span>
        <b>{visibly(product)} has no repository {visibly(wish.gone)} any more.</b> This is about
        {visibly(where.repository)} now. Choose below where it works.
      </span>
    </p>
  {:else if where.no_copy !== undefined}
    <p class="one" role="status">
      <span>
        <b>A private copy isn’t possible:</b> {visibly(where.no_copy)} Choose below where it works.
      </span>
    </p>
  {/if}
{/if}
{#if preparing && !preparing.allowed}
  {#if wish.refusesPreparing(product)}
    <div class="one" role="status">
      <p>This one begins without the commands that prepare the copy.</p>
      <button type="button" onclick={() => wish.refusePreparing(undefined)}>Ask me again</button>
    </div>
  {:else}
    {#key preparing.content}
      <PrepareAllow
        {id}
        {product}
        question={preparing}
        onAllow={() => wish.allowPreparing(product)}
        onRefuse={() => wish.refusePreparing(preparing.content)}
      />
    {/key}
  {/if}
{/if}

<style>
  .hello {
    display: grid;
    flex: 1;
    place-content: center;
    justify-items: center;
    gap: 6px;
    padding: 30px 10px;
    color: var(--flab-text-quiet);
    text-align: center;
  }

  h3 {
    margin: 0;
    color: var(--flab-text);
    font: inherit;
    font-size: 17px;
    font-weight: 600;
  }

  .hello button {
    margin-top: 10px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
