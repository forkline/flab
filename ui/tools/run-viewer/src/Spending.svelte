<script lang="ts">
import { format, type Run } from '@forkline/flab-tool'
import { duration, money, tokens } from './format.ts'

/** What the run used, next to what it may use. Also without a limit. */
const { run }: { run: Run } = $props()

/** What `continue` allowed counts. Without a record, only what the run began with is known. */
const allowed = $derived(run.allowed ?? run.limits)

const rows = $derived.by(() => {
  const { usage } = run
  const { cost, tokens: used } = usage
  const count = used && (used.total ?? used.input + used.output)
  const most = allowed?.cost
  const time = allowed?.seconds
  return [
    row(
      'Cost',
      money(usage),
      // Money in another currency says nothing about the limit.
      cost && most && cost.currency === most.currency ? cost.amount : undefined,
      most?.amount,
      most && format(most),
    ),
    row(
      'Tokens',
      tokens(usage),
      count ?? undefined,
      allowed?.tokens,
      allowed?.tokens === undefined ? undefined : format(allowed.tokens, { format: 'compact' }),
    ),
    row(
      'Worked',
      `${duration(usage.seconds)}${run.state === 'running' ? ' or more' : ''}`,
      usage.seconds,
      time,
      time === undefined ? undefined : duration(time),
    ),
  ]
})

function row(name: string, value = 'unknown', used?: number, most?: number, limit?: string) {
  return { name, value, used, most, limit, reached: used !== undefined && most !== undefined && used >= most }
}

/** How often each stage ran, and how often it may. */
const visits = $derived(
  run.stages
    .map(({ name }) => {
      const count = run.visits.filter((visit) => visit.stage === name).length
      const most = run.allowed?.visits[name] ?? run.limits?.visits
      return { name, count, most }
    })
    .filter(({ count }) => count > 0),
)
</script>

<dl class="spending" aria-label="Spending and limits">
  {#each rows as { name, value, used, most, limit, reached } (name)}
    <div>
      <dt>{name}</dt>
      <dd>
        {value}{limit === undefined ? ', no limit' : `, limit ${limit}`}
        {#if used !== undefined && most !== undefined}
          <meter min="0" max={most || 1} value={used} aria-hidden="true"></meter>
        {/if}
        {#if reached}<strong>Limit reached</strong>{/if}
      </dd>
    </div>
  {/each}
  {#if visits.length > 0}
    <div>
      <dt>Visits</dt>
      <dd>
        {#each visits as { name, count, most }, index (name)}
          <span>
            {name} {count}{most === undefined ? '' : ` of ${most}`}{index < visits.length - 1 ? ',' : ''}
          </span>
        {/each}
      </dd>
    </div>
  {/if}
  {#if run.allowed?.unmeasured}
    <div>
      <dt>Note</dt>
      <dd>You let it go on although its spending can’t be measured.</dd>
    </div>
  {/if}
</dl>

<style>
  dl {
    display: grid;
    flex: none;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
    gap: 4px 18px;
    font-size: var(--flab-type-size-small);
  }

  dl div {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }

  dt {
    flex: none;
    color: var(--flab-text-quiet);
  }

  dd {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 6px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  meter {
    width: 70px;
    height: 10px;
  }

  strong {
    color: var(--flab-attention-text);
  }
</style>
