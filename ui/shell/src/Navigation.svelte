<script lang="ts">
import Icon from './Icon.svelte'
import { chosenKeys } from './keys.svelte.ts'
import { shortcut } from './keys.ts'
import type { Workspace, WorkspaceId } from './workspaces.ts'

interface Props {
  position: 'side' | 'top' | 'narrow' | 'dock' | 'phone'
  workspaces: Workspace[]
  current: WorkspaceId
  /** All of the address of that one, with the conversation, so that its link adds no step. */
  address: string
  /** How many things wait for you, by workspace. */
  waiting: Partial<Record<WorkspaceId, number>>
  onNewWork(): void
  onCommands(): void
  /** How much is left to set up. Nothing leads there once that is done, or with sample data. */
  setUp?: number | undefined
  /** Missing where none can be made or ordered. */
  onWorkspaces?: (() => void) | undefined
}

const { position, workspaces, current, address, waiting, onNewWork, onCommands, setUp, onWorkspaces }: Props = $props()
</script>

<nav class={position} aria-label="Workspaces">
  {#if position !== 'phone' && position !== 'dock'}
    <strong>Flab</strong>
  {/if}
  <ul>
    {#each workspaces as { id, title, icon } (id)}
      <li>
        <a class="item" href="#{id === current ? address : id}" aria-current={id === current ? 'page' : undefined}>
          {#if icon}
            <Icon path={icon} size={position === 'phone' ? 21 : 18} />
          {:else}
            <span class="letter" aria-hidden="true">{Array.from(title)[0]}</span>
          {/if}
          {title}
          <!-- A name from a file can be one of an object's own, such as `constructor`. -->
          {#if Object.hasOwn(waiting, id) && waiting[id]}
            <span class="waiting">
              {waiting[id]}<span class="words">{' '}{waiting[id] === 1 ? 'needs' : 'need'} you</span>
            </span>
          {/if}
        </a>
      </li>
    {/each}
  </ul>
  {#if position !== 'phone'}
    <div class="more">
      <!-- Whether something is left is known only after the page is there, and can change later. This
        group is held at its end, so what comes first in it moves no other button under a press. -->
      {#if setUp || (setUp !== undefined && current === 'setup')}
        <a class="item" href="#setup" aria-current={current === 'setup' ? 'page' : undefined}>
          <Icon path="M9 11l3 3 8-8M20 12v7a1 1 0 01-1 1H5a1 1 0 01-1-1V5a1 1 0 011-1h11" />
          Setup
          {#if setUp}
            <span class="waiting">{setUp}<span class="words">{' '}to do</span></span>
          {/if}
        </a>
      {/if}
      <button class="item" onclick={onNewWork} aria-keyshortcuts={shortcut(chosenKeys.of('new_work'))} title={chosenKeys.of('new_work')}>
        <Icon path="M12 5v14M5 12h14" />
        <span>New work<span class="words">{' '}item</span></span>
      </button>
      <button class="item" onclick={onCommands} aria-keyshortcuts={shortcut(chosenKeys.of('commands'))} title={chosenKeys.of('commands')}>
        <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
        Commands
      </button>
      {#if onWorkspaces}
        <button class="item" onclick={onWorkspaces}>
          <Icon path="M4 4h7v16H4zM13 4h7v7h-7zM13 13h7v7h-7z" />
          Workspaces
        </button>
      {/if}
      <a class="item" href="#settings" aria-current={current === 'settings' ? 'page' : undefined}>
        <Icon path="M4 8h9M17 8h3M4 16h3M11 16h9M15 6v4M9 14v4" />
        Settings
      </a>
    </div>
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    background: var(--flab-navigation-fill);
    color: var(--flab-navigation-text);
  }

  strong {
    font-size: 19px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  ul,
  .more {
    display: flex;
    gap: 3px;
  }

  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: min(12px, var(--flab-shape-button));
    background: none;
    color: inherit;
    font-weight: 500;
    text-decoration: none;
    white-space: nowrap;
  }

  /* A workspace from a file has its first letter instead of a picture. */
  .letter {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
    border: 1.5px solid currentcolor;
    border-radius: 5px;
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    text-transform: uppercase;
  }

  .waiting {
    min-width: 22px;
    margin-left: auto;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12.5px;
    font-weight: 700;
    line-height: 20px;
    text-align: center;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .item:hover {
    box-shadow: inset 0 0 0 1px;
  }

  .item[aria-current] {
    background: var(--flab-navigation-selected-fill);
    color: var(--flab-navigation-selected-text);
    font-weight: 600;
  }

  .item:focus-visible {
    outline-color: var(--flab-navigation-text);
  }

  /* Side, and the narrow bar with the name below each picture. */

  .side,
  .narrow {
    flex-direction: column;
    overflow-y: auto;
    border-right: 1px solid var(--flab-line);
  }

  .side {
    width: 200px;
    padding: 16px 10px;
  }

  .side strong {
    padding: 2px 12px 12px;
  }

  .side ul,
  .side .more,
  .narrow ul,
  .narrow .more {
    flex-direction: column;
  }

  .side .item {
    width: 100%;
  }

  @media (pointer: fine) {
    .side .item {
      min-height: 40px;
    }
  }

  .side .more,
  .narrow .more,
  .top .more {
    margin: auto 0 0;
  }

  .narrow {
    align-items: center;
    width: 84px;
    padding: 18px 0;
  }

  .narrow strong {
    padding-bottom: 14px;
  }

  .narrow .waiting,
  .phone .waiting {
    position: absolute;
    top: 3px;
    left: calc(50% + 8px);
    margin: 0;
  }

  .narrow .item {
    flex-direction: column;
    justify-content: center;
    gap: 4px;
    width: 76px;
    min-height: 56px;
    padding: 0;
    font-size: 11.5px;
  }

  /* Top */

  .top {
    align-items: center;
    gap: 16px;
    overflow-x: auto;
    padding: 6px 18px;
    border-bottom: 1px solid var(--flab-line);
  }

  .top .more {
    margin: 0 0 0 auto;
  }

  /* Dock */

  .dock {
    order: 1;
    gap: 3px;
    align-self: center;
    margin: 0 0 18px;
    padding: 7px;
    border-radius: 16px;
    box-shadow:
      0 0 0 1px var(--flab-line),
      0 10px 30px rgb(0 0 0 / 0.2);
  }

  /* Phone */

  .phone {
    order: 1;
    padding: 8px 14px 20px;
    border-top: 1px solid var(--flab-line);
  }

  .phone ul {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .phone .item {
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    height: 56px;
    font-size: 12.5px;
    font-weight: 600;
  }
</style>
