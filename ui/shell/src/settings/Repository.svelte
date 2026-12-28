<script lang="ts">
/** The folder where Flab keeps what is the person's, and the name that Git writes on commits. */
import More from '../form/More.svelte'
import Row from '../form/Row.svelte'
import FlabForm from '../setup/FlabForm.svelte'
import GitForm from '../setup/GitForm.svelte'
import { type Page, shortPath } from '../setup/page.svelte.ts'
import { visibly } from '../visibly.ts'

const { page }: { page: Page } = $props()

const now = $derived(page.now)
const git = $derived(now.git)
const from = $derived([...new Set([git.name_from, git.email_from].filter((file) => file !== null))])
</script>

<ul class="card rows" aria-label="Flab repository">
  <Row
    key="flab"
    title="Folder"
    about="Your products and factories, as files."
    value={now.flab ? shortPath(now.flab) : undefined}
    state={now.flab ? undefined : now.flab_problem ? 'Has a problem' : 'Not set up'}
    tone="attention"
    open={page.open === 'flab'}
    fresh={page.saved.flab}
    onToggle={() => page.toggle('flab')}
  >
    <FlabForm ready={page.ready} {now} wisher={page.wisher} onDone={() => void page.close('flab')} />
    <More>
      <dl class="facts small">
        {#if now.flab}<dt>Folder</dt><dd><code>{visibly(now.flab)}</code></dd>{/if}
        <dt>Settings</dt>
        <dd><code>{visibly(now.settings.file)}</code></dd>
      </dl>
    </More>
  </Row>
  <Row
    key="git"
    title="Your name in Git"
    about="On each commit."
    value={git.name ?? undefined}
    state={git.ok ? undefined : 'Missing'}
    tone="attention"
    open={page.open === 'git'}
    fresh={page.saved.git}
    onToggle={() => page.toggle('git')}
  >
    <GitForm {now} wisher={page.wisher} onDone={() => void page.close('git')} />
    {#if from.length}
      <More>
        <dl class="facts small">
          <dt>From</dt>
          <dd>{#each from as file (file)}<div><code>{visibly(file)}</code></div>{/each}</dd>
        </dl>
      </More>
    {/if}
  </Row>
</ul>
