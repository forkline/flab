<!--
  Below the page of a repository: where what you see comes from, what can't be seen there, and how
  to make the page yours.
-->
<script lang="ts">
import file from '../../../examples/workspaces/one-repository.yaml?raw'
import { visibly } from './visibly.ts'
import type { Repository } from './where.ts'

interface Props {
  /** What Flab knows of it, or nothing. */
  known: Repository | undefined
  /** The list of what Flab knows is there. */
  isListed: boolean
  /** A connection gives agents. */
  hasAgents: boolean
  onSaid(words: string): void
}

const { known, isListed, hasAgents, onSaid }: Props = $props()

const names = (all: string[]) => all.map((one) => visibly(one)).join(', ')

async function copy() {
  try {
    await navigator.clipboard.writeText(file)
    onSaid('Copied. Save it as workspaces/one-repository.yaml in your Flab repository.')
  } catch {
    onSaid('The browser didn’t let Flab copy. The file is examples/workspaces/one-repository.yaml.')
  }
}
</script>

<footer>
  {#if isListed}
    <p class="small quiet">
      {#if !known}
        Flab has nothing from this address. A product’s file, a work item or a connection can name it.
      {:else}
        {known.products?.length
          ? `In the product ${names(known.products)}.`
          : 'No product names it, so there are no checks, factories or runs of Flab here.'}
        {known.connections?.length
          ? `Shown by ${names(known.connections)}.`
          : 'No connection has shown it.'}
      {/if}
      {#if hasAgents}
        Agents of a service that doesn’t say the repository aren’t here.
      {/if}
    </p>
  {/if}
  <button type="button" onclick={copy}>Copy this page as a file</button>
</footer>

<style>
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
  }

  p {
    flex: 1 1 280px;
  }
</style>
