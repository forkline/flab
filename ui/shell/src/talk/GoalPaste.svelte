<script lang="ts">
/** For a foreman elsewhere: the goal that it is linked to, and its notes, into the field. */
import type { Ref, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { visibly } from '../visibly.ts'
import { goalOf, wordsOfGoal } from './goal.ts'

interface Props {
  api: FlabApi
  conversation: Ref
  /** Puts it after what is in the field. Nothing is sent. */
  onPut(words: string): void
}

const { api, conversation, onPut }: Props = $props()

let goals = $state.raw<Work[]>([])
let problem = $state<string>()

let reader: ReturnType<FlabApi['reader']> | undefined
async function look() {
  reader?.close()
  const mine = api.reader('flab', () => void look())
  reader = mine
  const { connection, id } = conversation
  try {
    const all = (await mine.list('flab/work', null)) as Work[]
    const linked = all.filter((work) =>
      work.links?.some((link) => link.connection === connection && link.id === id),
    )
    const found = await Promise.all(linked.map((work) => goalOf(api, work)))
    goals = [...new Map(found.flatMap((goal) => (goal ? [[goal.ref.id, goal]] : []))).values()]
  } catch {
    // Without the list, there is nothing to offer.
    goals = []
  }
}
$effect(() => {
  void [conversation.connection, conversation.id]
  untrack(() => void look())
  return () => reader?.close()
})

async function put(goal: Work) {
  problem = undefined
  const mine = api.reader('flab', () => {})
  try {
    const notes = goal.notes?.revision ? (await mine.notes(goal.ref)).text : ''
    onPut(wordsOfGoal(goal, notes))
  } catch (error) {
    problem = `That didn’t work. ${(error as Error).message}`
  } finally {
    mine.close()
  }
}
</script>

{#each goals as goal (goal.ref.id)}
  <p class="small">
    <button type="button" onclick={() => put(goal)}>Put them into the field</button>
    <span class="quiet">
      The goal “{visibly(goal.title)}”{goal.notes?.revision ? ' and its notes' : ''}. You see all of
      it, and send it or not.
    </span>
  </p>
{/each}
{#if problem}
  <p class="small" role="alert">{problem}</p>
{/if}

<style>
  p {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    overflow-wrap: anywhere;
  }
</style>
