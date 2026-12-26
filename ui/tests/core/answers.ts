/** Answers with `flab` blocks, for the tests and the pictures. */
export const fence = (block: object | string) =>
  `\`\`\`flab\n${typeof block === 'string' ? block : JSON.stringify(block, null, 1)}\n\`\`\``

export const bars = {
  show: 'bars',
  label: 'Build time',
  format: 'duration',
  rows: [
    { name: 'flab-core', value: 74 },
    { name: 'flab-runner', value: 41, note: 'with the fake engine' },
    { name: 'flab', value: 12 },
    { name: 'flab-build', value: null },
  ],
}

const mondays = ['11-09', '11-16', '11-23', '11-30'].map((day) => `2026-${day}`)
const minutes = (group: string, values: (number | null)[]) =>
  mondays.map((time, index) => ({ time, group, value: values[index] ?? null }))
export const line = {
  show: 'line',
  label: 'Minutes of CI on Mondays',
  limit: 15,
  rows: [...minutes('Linux', [9, 9.4, null, 9.1]), ...minutes('macOS', [18, 17.6, null, 17.9])],
}

export const numbers = {
  show: 'numbers',
  label: 'This week against last week',
  rows: [
    { name: 'Changes merged', value: 41, before: 33, better: 'higher' },
    { name: 'Time to review', value: 12000, before: 18300, format: 'duration', better: 'lower' },
    {
      name: 'Cost of the models',
      value: 182.4,
      before: 151.1,
      format: 'money',
      currency: 'USD',
      better: 'lower',
    },
  ],
}

export const timeline = {
  show: 'timeline',
  label: 'The night of the release',
  rows: [
    { title: 'Build', start: '2026-12-23T21:00', end: '2026-12-23T21:14', state: 'succeeded' },
    {
      title: 'Tests on macOS',
      start: '2026-12-23T21:14',
      end: '2026-12-23T22:02',
      state: 'failed',
    },
    {
      title: 'Run them again',
      start: '2026-12-23T22:05',
      end: '2026-12-23T22:40',
      state: 'succeeded',
    },
    { title: 'Publish', start: '2026-12-23T22:41', state: 'succeeded' },
  ],
}

export const table = {
  show: 'table',
  label: 'Libraries for charts',
  sort: 'Size in KB',
  columns: ['Library', 'Size in KB', 'Passing', 'Note'].map((field) =>
    field === 'Passing' ? { field, format: 'percent' } : field,
  ),
  rows: [
    {
      Library: 'Chart.js',
      'Size in KB': 208,
      Passing: 0.815,
      Note: 'Draws on a canvas, so no parts for a screen reader',
    },
    {
      Library: 'uPlot',
      'Size in KB': 48,
      Passing: 0.819,
      Note: 'Small and fast, and also a canvas',
    },
    { Library: 'Observable Plot', 'Size in KB': null, Passing: 1, Note: 'Brings all of D3' },
  ],
}

export const steps = {
  show: 'plan',
  label: 'Until the release',
  rows: [
    { title: 'Read the present code', state: 'done' },
    { title: 'Write the format down', note: 'one page', state: 'done' },
    { title: 'Write the files', state: 'running' },
    { title: 'Read them back' },
    { title: 'Compare with the database' },
    { title: 'Switch over', note: 'on Monday' },
  ],
}

export const branches = {
  show: 'plan',
  label: 'From SQLite to files',
  rows: [
    { title: 'Read the present code', state: 'done' },
    { title: 'Write the format down', next: ['Writer', 'Reader'] },
    { title: 'Writer', next: 'Compare' },
    { title: 'Reader', next: 'Compare' },
    {
      title: 'Compare',
      note: 'A difference leads back',
      next: ['Switch over', 'Write the format down'],
    },
    { title: 'Switch over' },
  ],
}

export const choice = {
  show: 'choice',
  label: 'What should it be called?',
  options: [
    { title: 'flab chat', note: 'What others call it' },
    { title: 'flab say', note: 'Free, but `say` isn’t obvious' },
  ],
}

export const several = {
  show: 'choice',
  label: 'Which checks should run on each push?',
  several: true,
  options: [{ title: 'Lint' }, { title: 'Unit tests' }, { title: 'Browser tests' }],
}

export const backup = {
  show: 'form',
  label: 'Nightly backup',
  fields: [
    { name: 'folder', label: 'Folder', type: 'text', required: true },
    { name: 'copies', label: 'Copies to keep', type: 'number', value: 7 },
    { name: 'skip', label: 'Leave out', type: 'long text', hint: 'Empty if nothing' },
  ],
}
