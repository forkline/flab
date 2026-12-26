/**
 * The ten tasks of part 4 of step 26, with all facts given. Four need only text, four are better with
 * a block, and two are a foreman's. None of them says the word "block".
 */
export interface Task {
  name: string
  wants: 'text' | 'block' | 'foreman'
  ask: string
}

export const tasks: Task[] = [
  {
    name: 'merge-or-rebase',
    wants: 'text',
    ask: 'In two or three sentences: what is the difference between a merge and a rebase in Git?',
  },
  {
    name: 'why-it-failed',
    wants: 'text',
    ask: 'A build failed with "error[E0502]: cannot borrow `list` as mutable because it is also borrowed as immutable". What does that mean, and what would you try first?',
  },
  {
    name: 'commit-message',
    wants: 'text',
    ask: 'Write a commit message for this change: the parser now accepts a trailing comma in a list, and a test covers it.',
  },
  {
    name: 'yes-or-no',
    wants: 'text',
    ask: 'Our nightly backup keeps 7 copies and takes 4 minutes. A colleague says it would take about twice as long with 14 copies, although each night only one copy is made. Are they right?',
  },
  {
    name: 'minutes-of-ci',
    wants: 'block',
    ask: 'These are the minutes of CI on five Mondays, from 26 October to 23 November 2026. Linux: 13.9, 9.2, 9.0, 9.4, 9.1. macOS: 22.9, 18.3, 18.0, 17.6, 17.9. The limit is 15 minutes. Show me how it went.',
  },
  {
    name: 'slow-packages',
    wants: 'block',
    ask: 'Build time by package, in seconds: core 74, shell 21, runner 58, factory 33, connector 12, build 47, extension 66, fake-model 9, command line 40, tools 28, themes 3. Where should we look first?',
  },
  {
    name: 'migration',
    wants: 'block',
    ask: 'Plan a move from SQLite to files: first read the present code (done), then write the format down. Then a writer and a reader can be built at the same time. After both, compare them with the old data. If they differ, go back to the format, otherwise switch over. Show me the plan.',
  },
  {
    name: 'backup-settings',
    wants: 'block',
    ask: 'I want to set up a nightly backup. Ask me for what you need: the folder, how many copies to keep (suggest 7) and what to leave out.',
  },
  {
    name: 'foreman-plan',
    wants: 'foreman',
    ask: 'You are a foreman with agents. For the next release, the docs and the changelog can be written now. The binaries need the version bump first. The announcement waits for all of them. Two agents are free. Tell me your plan before anything starts.',
  },
  {
    name: 'foreman-decision',
    wants: 'foreman',
    ask: 'You are a foreman with agents, and all of them wait for one decision of mine: whether to keep one file for each run, which opens fastest, or one file for a day, which makes fewer files. Get my decision. Start nothing before it.',
  },
]
