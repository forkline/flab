/** Engines that shorten what they remember or run into a limit, for the tests and the pictures. */
import { join } from 'node:path'
import type { Bench, Step } from './bench.ts'

/** As ACP says it. */
export const summary: Step = {
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: { sessionUpdate: 'compaction_update', compactionId: 'c1', status: 'completed' },
    },
  ],
}

/** As OpenCode says it of a limit for which the provider named no time. */
export const limited: Step = {
  fail: {
    code: -32603,
    message: 'Internal error: Free usage limit reached.',
    data: { errorName: 'provider.free-limit', status: 429 },
  },
}

/** Today at 15:00 on this computer's clock, in seconds. */
export const atThree = () => new Date().setHours(15, 0, 0, 0) / 1000

/** Conversations go to a Claude Code whose subscription is at its limit until this time. */
export function withClaudeAtItsLimit(bench: Bench, resetsAt: number) {
  const target = process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target')
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = join(target, 'debug/examples/fake-claude')
  const said = { status: 'rejected', resetsAt, rateLimitType: 'five_hour' }
  const turn = [
    { send: { type: 'rate_limit_event', rate_limit_info: said } },
    { error: 'You’ve hit your 5-hour limit · resets 3pm' },
  ]
  bench.write('claude/script.json', JSON.stringify({ turns: [turn] }))
  bench.changeSettings({
    engines: { claude: ['flab:claude'] },
    conversation: { engine: 'claude' },
    tool_maker: undefined,
  })
}
