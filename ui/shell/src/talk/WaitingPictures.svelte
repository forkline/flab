<script lang="ts">
/** The pictures of a message that waits. */
import { visibly } from '../visibly.ts'
import type { FieldPictures } from './field-pictures.svelte.ts'
import { nameOf } from './kept-pictures.ts'
import type { Picture, Talks } from './source.ts'
import Thumb from './Thumb.svelte'

interface Props {
  conversation: string
  list: readonly Picture[]
  talks: Talks
  /** Where one opens large. */
  pictures: FieldPictures
  refuses(event: Event): boolean
}

const { conversation, list, talks, pictures, refuses }: Props = $props()
const named = $derived(list.map((one) => ({ id: one.id, name: nameOf(one) })))
const read = (id: string) => talks.picture(conversation, id)
</script>

<ul aria-label="Its pictures">
  {#each named as { id, name } (id)}
    <li>
      <Thumb
        {name}
        whole={() => read(id)}
        {refuses}
        onOpen={() => (pictures.large = { name, whole: () => read(id) })}
      />
      <span class="words">{visibly(name)}</span>
    </li>
  {/each}
</ul>

<style>
  ul {
    display: flex;
    flex: 1 0 100%;
    flex-wrap: wrap;
    gap: 6px;
  }

  li {
    position: relative;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }
</style>
