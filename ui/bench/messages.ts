/**
 * Made-up conversations about code, the same ones every time, as the files of a conversation have
 * them. Of ten messages, two are questions, four are tool calls, one is a change, one is short and
 * two are answers, one of them long.
 */
import { bars, fence } from '../tests/core/answers.ts'

/** Always the same numbers between 0 and 1, so that two measurements have the same messages. */
function numbers(seed: number) {
  let state = seed
  return () => {
    state = (state * 1_664_525 + 1_013_904_223) % 4_294_967_296
    return state / 4_294_967_296
  }
}

const words =
  'the receipt rounds each line before the total so a cent can get lost when the tax rate has more than two digits and this only shows for a refund because it subtracts what was rounded already we keep the amounts as whole cents until the end then round once with half to even which is what the bank does'.split(
    ' ',
  )

function writer(random: () => number) {
  const pick = <T>(list: readonly T[]) => list[Math.floor(random() * list.length)] as T
  const sentence = (count: number) => {
    const said = Array.from({ length: count }, () => pick(words)).join(' ')
    return `${said.charAt(0).toUpperCase()}${said.slice(1)}.`
  }
  const paragraph = () =>
    Array.from({ length: 2 + Math.floor(random() * 4) }, () => sentence(8 + random() * 14)).join(
      ' ',
    )
  const code = (lines: number) =>
    Array.from({ length: lines }, (_, n) =>
      n % 6 === 5
        ? '}'
        : `${n % 6 ? '  ' : ''}const ${pick(words)}${n} = round(${pick(words)}, ${n})`,
    ).join('\n')
  /** About 2,500 characters, with everything that Markdown has. */
  const answer = () =>
    [
      paragraph(),
      `## ${sentence(4)}`,
      `${paragraph()} It is in \`src/${pick(words)}.ts\`, and **${sentence(3)}**`,
      Array.from({ length: 4 }, () => `- ${sentence(10)}`).join('\n'),
      `\`\`\`ts\n${code(8 + Math.floor(random() * 24))}\n\`\`\``,
      paragraph(),
      `| Case | Before | After |\n| --- | --- | --- |\n${Array.from({ length: 4 }, () => `| ${pick(words)} | ${Math.floor(random() * 999)} | \`${pick(words)}\` |`).join('\n')}`,
      paragraph(),
    ].join('\n\n')
  const output = (lines: number) =>
    Array.from({ length: lines }, (_, n) => `${n + 1}: ${sentence(9)}`).join('\n')
  return { pick, sentence, answer, output }
}

/** A block that asks Flab, for work items that the measurement adds. */
const open = {
  show: 'table',
  label: 'Open work',
  query: { from: 'flab/work', where: { state: 'open' }, sort: 'created' },
  columns: ['title', 'state'],
}

/** The session that the engine of the measurement says it has. */
export const session = 's1'

export const chunk = (text: string, messageId: string) => ({
  sessionUpdate: 'agent_message_chunk',
  messageId,
  content: { type: 'text', text },
})

/** What an engine sends, as the record has it. */
export const notified = (update: object) => ({
  type: 'engine.notified',
  method: 'session/update',
  params: { sessionId: session, update },
})

export function toolCall(id: string, title: string, output: string) {
  return [
    notified({ sessionUpdate: 'tool_call', toolCallId: id, title, kind: 'execute' }),
    notified({
      sessionUpdate: 'tool_call_update',
      toolCallId: id,
      status: 'completed',
      rawOutput: { output, metadata: { exit: 0 } },
    }),
  ]
}

/** A block of code with this many lines, with a comment, a string and a number here and there. */
function program(lines: number) {
  const body = Array.from({ length: lines }, (_, n) => {
    const at = n % 8
    if (at === 0) return `/** What line ${n} of a receipt costs, in whole cents. */`
    if (at === 1) return `export async function cost${n}(amount: number, rate = 0.19) {`
    if (at === 2) return `  if (amount < 0) throw new Error('less than nothing, in line ${n}')`
    if (at === 3) return '  // Once, at the end, and not in each step.'
    if (at === 4) return `  const total = await round(amount * (1 + rate), ${n % 5})`
    if (at === 5) return "  return { total, words: 'in cents', isWhole: true }"
    return at === 6 ? '}' : ''
  })
  return `\`\`\`ts\n${body.join('\n')}\n\`\`\``
}

/**
 * The lines of `said.jsonl` and `events.jsonl` for this many messages, after the first turn that
 * the conversation was made with. `by` is who wrote the first one. `lines` are those of a block of
 * code in one more answer at the end.
 */
export function conversation(count: number, by: object, lines = 0) {
  const random = numbers(7)
  const { pick, sentence, answer, output } = writer(random)
  const said: object[] = []
  const events: object[] = []
  const started = Date.now() - 86_400_000
  let id = 1_000_000
  let turn = 1
  const at = () => new Date(started + id).toISOString()
  const add = (...more: object[]) => {
    for (const event of more) events.push({ id: ++id, at: at(), ...event })
  }
  const code = (groups: number, round: string) =>
    Array.from(
      { length: groups },
      (_, n) =>
        `// Rate ${n}, checked against the published table\nexport function convert${n}(amount: number, scale = 100) {\n  return ${round}(amount * ${n}.19 * scale) / scale\n}\n`,
    ).join('')

  for (let n = 0; n < count; n++) {
    const mark = `Message ${n}.`
    const title = `${pick(['Read', 'Search', 'cargo test', 'git diff --stat', 'Edit'])} ${pick(words)}`
    const step = n % 10
    if (step === 0 || step === 6) {
      if (turn > 1) add({ type: 'turn.ended', stop_reason: 'end_turn', turn })
      turn++
      const message = `m${turn}`
      const text = `${mark} ${sentence(6 + random() * 20)}`
      said.push({ id: message, at: at(), by, type: 'message', text })
      add({ type: 'message.sending', message, turn })
    } else if (step === 5) {
      add(notified(chunk(`${mark} ${sentence(12)}`, `a${n}`)))
    } else if (step === 9) {
      const blocks = [n % 50 === 9 && fence(bars), n % 100 === 59 && fence(open)]
      const text = [`${mark} ${answer()}`, ...blocks.filter(Boolean)].join('\n\n')
      add(notified(chunk(text, `a${n}`)))
    } else if (step === 4) {
      // One in five is large.
      const groups = n % 50 === 4 ? 200 : 1 + Math.floor(random() * 8)
      const path = `/shop/src/${pick(words)}-${n}.ts`
      const diff = {
        type: 'diff',
        path,
        oldText: code(groups, 'Math.round'),
        newText: code(groups, 'roundHalfEven'),
      }
      add(
        notified({
          sessionUpdate: 'tool_call',
          toolCallId: `t${n}`,
          title: `Edit ${path}`,
          kind: 'edit',
          content: [diff],
        }),
        notified({ sessionUpdate: 'tool_call_update', toolCallId: `t${n}`, status: 'completed' }),
      )
    } else if (n % 100 === 78) {
      const child = (more: object) => ({
        type: 'engine.notified',
        method: 'opencode/session/child_update',
        params: { childSessionId: `c${n}`, parentSessionId: session, title: `Look ${n}`, ...more },
      })
      add(
        child({ type: 'status', status: 'running' }),
        child({ type: 'update', update: chunk(sentence(20), 'x') }),
        child({ type: 'update', update: chunk(answer(), 'y') }),
        child({ type: 'status', status: 'completed' }),
      )
    } else {
      // One in five is long, as when an agent reads a whole file.
      add(...toolCall(`t${n}`, title, output(step === 3 ? 400 : 5 + Math.floor(random() * 40))))
    }
  }
  if (lines > 0) add(notified(chunk(`Here it is.\n\n${program(lines)}`, 'code')))
  add({ type: 'turn.ended', stop_reason: 'end_turn', turn })
  return { said, events }
}

/** Answers without an end, in pieces of 4 characters, each with the name of its message. */
export function* pieces(length = 4): Generator<{ text: string; message: string }> {
  const { answer } = writer(numbers(11))
  for (let n = 0; ; n++) {
    const text = answer()
    for (let at = 0; at < text.length; at += length) {
      yield { text: text.slice(at, at + length), message: `s${n}` }
    }
  }
}

/** Says when it was sent, for the page to find in what it shows. Only between two words. */
export const stamp = (at: number) => `‹${at}› `
export const stamps = /‹(\d{13})›/g
