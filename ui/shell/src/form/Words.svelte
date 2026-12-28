<script lang="ts">
/** A sentence of the core, in which what is between backticks is a name to type or a command. */
import { visibly } from '../visibly.ts'

const { text }: { text: string } = $props()

const pieces = $derived(text.split(/`([^`\n]+)`/))
</script>

{#each pieces as piece, number (number)}{#if number % 2}<code>{visibly(piece)}</code>{:else}{visibly(piece)}{/if}{/each}
