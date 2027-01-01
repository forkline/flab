<script lang="ts">
/** The version of an engine, how well it was tried, and whether somebody is signed in. */
import { type Says, signInOf, versionOf } from './says.ts'

interface Props {
  says: Says | undefined
}

const { says }: Props = $props()
</script>

{#if says === 'asking'}
  <p class="small quiet">Flab asks for its version…</p>
{:else if says === 'cannot'}
  <p class="small quiet">Its version and whether somebody is signed in aren’t known: Flab can’t ask it.</p>
{:else if says === 'unheard'}
  <p class="small quiet">Its version and whether somebody is signed in aren’t known: Flab couldn’t ask just now.</p>
{:else if says}
  <!-- That nobody is signed in is said with what to do about it, where this stands. -->
  <p class="small quiet">{versionOf(says)}{says.signed_in === false ? '' : ` ${signInOf(says)}`}</p>
{/if}

<style>
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
