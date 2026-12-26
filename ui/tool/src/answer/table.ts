/**
 * What a `flab` block can have: its kinds, their names and their limits. The reader takes its names
 * from here, and the instruction for the agents is made from it (`instruction.ts`), so the two can't
 * drift apart. See `docs/blocks-in-answers.md`.
 */

/** Bytes of one block. */
export const mostBytes = 65_536
/** Blocks in one answer. */
export const mostBlocks = 10
export const mostColumns = 12
/** Texts to choose from in one field of a form. */
export const mostFieldOptions = 100

export const formats = [
  'number',
  'compact',
  'money',
  'percent',
  'duration',
  'date',
  'time',
] as const
export const fieldTypes = ['text', 'long text', 'number', 'choice', 'yes or no'] as const
export const betters = ['lower', 'higher'] as const

/**
 * The kinds of blocks. `list` is the name of its rows, `entry` what one of them is called, and `most`
 * how many there can be. `?` marks a name that can be left out. `show`, `label` and the list are
 * needed for every kind, so they aren't named again.
 */
export const kinds = {
  table: {
    list: 'rows',
    most: 1_000,
    entry: [] as const,
    besides: ['columns?', 'sort?'],
    column: ['field', 'title?', 'format?', 'currency?', 'state?'],
  },
  bars: {
    list: 'rows',
    most: 100,
    entry: ['name', 'value', 'group?', 'note?'],
    besides: ['limit?', 'format?', 'currency?'],
  },
  line: {
    list: 'rows',
    most: 1_000,
    entry: ['time', 'value', 'group?'],
    besides: ['limit?', 'format?', 'currency?'],
  },
  numbers: {
    list: 'rows',
    most: 6,
    entry: ['name', 'value', 'before?', 'better?', 'note?', 'format?', 'currency?'],
    besides: [],
  },
  timeline: {
    list: 'rows',
    most: 100,
    entry: ['title', 'start', 'end?', 'state?'],
    besides: [],
  },
  plan: { list: 'rows', most: 30, entry: ['title', 'note?', 'state?', 'next?'], besides: [] },
  choice: { list: 'options', most: 12, entry: ['title', 'note?'], besides: ['several?'] },
  form: {
    list: 'fields',
    most: 12,
    entry: ['name', 'label?', 'type?', 'required?', 'hint?', 'options?', 'value?'],
    besides: [],
  },
} as const

export type Kind = keyof typeof kinds

/** The names without their marks. */
export const bare = (names: readonly string[]) => names.map((name) => name.replace(/\?$/, ''))

/** Blocks with a `query` that one answer can have. */
export const mostLive = 2
/** Blocks that ask at the same time in one conversation. */
export const mostAsking = 4
/** An answer with at least this many after it asks only once somebody presses. */
export const oldAfter = 20

/** The kinds that can have `query` in place of `rows`, each with its most rows. */
export const liveKinds = { table: 1_000, bars: 100, line: 1_000, numbers: 6 } as const
export type LiveKind = keyof typeof liveKinds

/** What a field of a query holds, which says what can be done with it and how it is written. */
export type Holds = 'text' | 'time' | 'money' | 'duration' | 'number'

/**
 * What a query in an answer can ask for: only what Flab keeps itself, so that nothing is run and
 * nobody else is asked. The fields are those of `flab-factory`, and a test compares them.
 */
export const askable = {
  'flab/run': {
    one: 'run',
    many: 'runs',
    since: true,
    columns: ['title', 'state'],
    fields: {
      repository: 'text',
      id: 'text',
      title: 'text',
      state: 'text',
      product: 'text',
      factory: 'text',
      factory_version: 'text',
      work: 'text',
      started: 'time',
      ended: 'time',
      cost: 'money',
      currency: 'text',
      tokens: 'number',
      seconds: 'duration',
      branch: 'text',
      branch_commit: 'text',
      of: 'text',
      of_commit: 'text',
      checked_here: 'text',
    },
  },
  'flab/work': {
    one: 'work item',
    many: 'work items',
    since: true,
    columns: ['title', 'state', 'next_step'],
    fields: {
      repository: 'text',
      id: 'text',
      title: 'text',
      state: 'text',
      product: 'text',
      next_step: 'text',
      waiting_for: 'text',
      look_again: 'time',
      created: 'time',
      changed: 'time',
    },
  },
  'flab/product': {
    one: 'product',
    many: 'products',
    since: false,
    columns: ['title', 'factory', 'runs'],
    fields: {
      id: 'text',
      title: 'text',
      factory: 'text',
      factory_version: 'text',
      runs: 'number',
    },
  },
} as const satisfies Record<
  string,
  {
    one: string
    many: string
    since: boolean
    columns: readonly string[]
    fields: Record<string, Holds>
  }
>

export type Askable = keyof typeof askable
