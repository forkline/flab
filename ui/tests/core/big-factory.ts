/** A factory with many stages and many ways back, for pictures and measurements. */
const words = [
  'plan',
  'design',
  'data',
  'api',
  'build',
  'unit',
  'review',
  'docs',
  'style',
  'copy',
  'access',
  'speed',
  'security',
  'merge',
  'stage',
  'smoke',
  'migrate',
  'seed',
  'canary',
  'observe',
  'rollout',
  'notes',
  'announce',
  'cleanup',
  'release',
]

export function bigFactory(name = 'big', count = 25) {
  const stages = Array.from({ length: count }, (_, at) => words[at % words.length] as string)
  const lines = stages.map((stage, at) => {
    const on = stages[at + 1] ?? 'done'
    const back = stages[Math.max(0, at - 3)] as string
    if (at % 8 === 7) {
      return `  ${stage}: { ask: Is the ${stage} good?, next: { accept: ${on}, reject: ${back} } }`
    }
    if (at % 3 === 0) {
      return `  ${stage}: { worker: builder, checks: [test], next: { passed: ${on}, failed: ${stage} } }`
    }
    const far = at % 7 === 6 ? `, redo: ${stages[1]}` : ''
    return `  ${stage}: { worker: reviewer, next: { approved: ${on}, changes: ${back}${far} } }`
  })
  return `name: ${name}\nstart: ${stages[0]}\nlimits: { visits: 4 }\nstages:\n${lines.join('\n')}\n`
}

export const workers = ['builder', 'reviewer'].map((name) => [
  name,
  `---\nengine: ${name}\nmodel: fake/m\n---\nYou are the ${name}.\n`,
]) as [string, string][]
