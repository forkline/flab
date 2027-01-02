import type { AddedActionResult, AgentRow, ConnectionAgents, Ref } from '@forkline/flab-tool'
import type { ActionValues } from '@forkline/flab-tool/protocol'
import {
  type Edited,
  type NewRun,
  NoReply,
  Refusal,
  type Source,
  type Started,
  sentence,
  type Understood,
} from './api.ts'
import type { Mine, NewConnection, Share } from './connections.ts'
import { followEvents } from './events.ts'
import { counted } from './leaving.ts'
import { talksOf } from './talk/source.ts'
import { isThere } from './talk/there.ts'
import { keyOf } from './tools.ts'

interface Access {
  /** The key of this page, if it's signed in. It is never sent. */
  key(): string | null
  /** Asks whoever has the port to prove that it is Flab. */
  ask(key: string): ReturnType<typeof askFlab>
  /** Flab doesn't know this key. */
  refused(key: string): void
  /** Looks whether Flab knows it by now. */
  tryAgain(): Promise<void>
  /** Flab knows it. */
  isBack(): void
}

/** The core's HTTP API. See `crates/flab-core/src/http.rs`. */
export function coreSource(access: Access): Source {
  /** The stream of events is open, in this tab or another one, so who proved to be Flab is there. */
  let live = false
  /** The last pass. It counts for one `flab serve`, so an old one is worth nothing to anybody. */
  let last: { key: string; pass: string } | undefined
  /** The question that is on its way, for everything that waits for it. */
  let asking: { key: string; pass: Promise<string> } | undefined

  /** What to send instead of the key. Fails unless Flab is there. */
  async function passFor(key: string, mustAsk: boolean): Promise<string> {
    if (live && !mustAsk && last?.key === key) return last.pass
    const joins = asking?.key === key
    try {
      return await question(key)
    } catch (error) {
      // That one was asked before, and its time can have been nearly over. So it says nothing about
      // now, and one that only joined it asks once more.
      if (joins && error instanceof NoReply) return question(key)
      throw error
    }
  }

  function question(key: string): Promise<string> {
    if (asking?.key === key) return asking.pass
    const mine = { key, pass: ask(key) }
    asking = mine
    const done = () => {
      if (asking === mine) asking = undefined
    }
    mine.pass.then(done, done)
    return mine.pass
  }

  async function ask(key: string) {
    const flab = await access.ask(key)
    if (flab.is === 'gone') throw new NoReply()
    if (flab.is === 'unknown') {
      access.refused(key)
      throw new Refusal(401, 'This page isn’t signed in any more.')
    }
    last = { key, pass: flab.pass }
    return flab.pass
  }

  /** Sends nothing before Flab proved that it is there. Fails with `NoReply` or a `Refusal`. */
  async function send(
    path: string,
    init: RequestInit = {},
    tool: string | null = null,
    mustAsk = false,
  ) {
    const key = access.key()
    if (key === null) throw new Refusal(401, 'This page isn’t signed in.')
    const headers = new Headers()
    if (init.body !== undefined)
      headers.set(
        'Content-Type',
        init.body instanceof Blob ? 'application/octet-stream' : 'application/json',
      )
    if (tool !== null) headers.set('Flab-Claimed-Tool', tool)
    const once = async (mustAsk: boolean) => {
      headers.set('Authorization', `Bearer ${await passFor(key, mustAsk)}`)
      return fetch(`/api/${path}`, { ...init, headers }).catch(() => {
        throw new NoReply()
      })
    }
    let response = await once(mustAsk)
    // The pass can be of a `flab serve` that ended. Flab did nothing with this one, so it's sent again.
    if (response.status === 401) response = await once(true)
    if (response.ok) return response
    // It knew the key a moment ago, so this is no answer to believe. The next question tells.
    if (response.status === 401) throw new NoReply()
    const answer = await response.json().catch(() => {
      throw new NoReply()
    })
    const { error, revision, conversation } = answer
    throw new Refusal(response.status, sentence(String(error)), revision, conversation)
  }

  async function get(path: string) {
    const response = await send(path)
    return response.json().catch(() => {
      throw new NoReply()
    })
  }

  async function post(path: string, body: unknown, tool: string | null, signal?: AbortSignal) {
    const init = { method: 'POST', body: JSON.stringify(body), signal: signal ?? null }
    return (await send(path, init, tool)).json()
  }

  /** A picture that a message names. What it is, Flab says, and it takes only a few kinds. */
  async function picture(conversation: string, id: string) {
    const response = await send(pathOf('conversations', conversation, 'pictures', id))
    const data = await response.arrayBuffer().catch(() => {
      throw new NoReply()
    })
    const mime = response.headers.get('Content-Type') ?? ''
    if (!/^image\/(png|jpeg|gif|webp)$/.test(mime)) throw new Error('Flab gave no picture.')
    return { mime, data }
  }

  /** What Flab says about something that should have changed. */
  async function change(path: string, body: unknown, tool: string | null, signal?: AbortSignal) {
    try {
      return { result: 'done', value: await post(path, body, tool, signal) } as const
    } catch (error) {
      return whyNot(error)
    }
  }

  /** A change that the page doesn't wait for, or that leaving the page would cut off. */
  const keeping = (path: string, body: unknown) => counted(post(path, body, null))

  const readLine = (line: string): Promise<Understood> => {
    const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
    return post('work/read-line', { line, time_zone: timeZone }, null)
  }

  /** The values are flat and only texts, because they come from a tool. Empty ones remove a field. */
  async function changesOf(values: ActionValues = {}) {
    const { revision, text, product, part_of, next_step, waiting_for, waiting_type, look_again } =
      values
    const given = (value: string | number | undefined) =>
      value === undefined ? undefined : String(value).trim() || null
    const wait = given(waiting_for)
    const type = waiting_type ?? 'text'
    const waits = async (what: string) => {
      if (type === 'date') return { type, date: await dateOf(what) }
      return type === 'text' ? { type, text: what } : { type, name: what }
    }
    const again = given(look_again)
    // What is undefined isn't sent.
    return {
      revision,
      text,
      product: given(product),
      part_of: given(part_of),
      next_step: given(next_step),
      waiting_for: wait && (await waits(wait)),
      look_again: again && (await dateOf(again)),
    }
  }

  /** A date in words, or as Flab writes it. Flab never guesses. */
  async function dateOf(words: string) {
    const { text, look_again, unclear } = await readLine(words)
    if (!text && look_again) return look_again
    if (/^\d{4}-\d\d-\d\d(T|$)/.test(words)) return words
    const why = unclear ? `: ${unclear}.` : '. Try “tomorrow at 10”, “24 December” or 2026-12-24.'
    throw new Refusal(400, `Flab can’t read the date “${words}”${why}`)
  }

  /** Runs a command, and hands on what it prints as it comes: one JSON object on each line. */
  async function follow(
    tool: string,
    command: string,
    body: object,
    signal: AbortSignal,
    onText: (text: string) => Promise<void>,
  ): ReturnType<Source['commands']['run']> {
    try {
      const init = { method: 'POST', body: JSON.stringify(body), signal }
      const response = await send(commandPath(tool, command, 'run'), init, tool)
      if (!response.headers.get('Content-Type')?.includes('ndjson')) return await response.json()
      for await (const line of linesOf(response)) {
        if ('ended' in line) return line.ended
        await onText(line.text)
      }
    } catch (error) {
      const { result, reason } = whyNot(error)
      return { result, reason: reason ?? gone }
    }
    return { result: 'unknown', reason: gone }
  }

  /**
   * The last save of each value. The next one waits for it, because two requests at the same time can
   * arrive in either order, and then the older value would stay.
   */
  const saving = new Map<string, Promise<unknown>>()

  /** Stores a value of a tool, and gives back what is there afterwards. */
  async function store(tool: string, key: string, json: string, onlyIfMissing: boolean) {
    const body = { key, value: JSON.parse(json), only_if_missing: onlyIfMissing }
    return JSON.stringify((await post(storeOf(tool), body, tool)).value)
  }

  return {
    async read({ connection, kind, id }, offset = 0, onlyOfRuns = false) {
      if (kind === 'flab/ticket')
        return post(pathOf('connections', connection, 'ticket'), { id }, null)
      if (kind === 'flab/evidence') {
        const [run, ...rest] = id.split('/')
        const of = onlyOfRuns ? '&of=run' : ''
        return get(`${pathOf('runs', run, 'evidence', ...rest)}?offset=${offset}${of}`)
      }
      if (kind === 'flab/day') return get(`${pathOf('day', id)}?${here()}`)
      // `<product>/<name>`
      if (kind === 'flab/note') return get(pathOf('notes', ...id.split('/')))
      if (kind === 'flab/connection') {
        const all = await post('agents/of', { connection: id }, null)
        const [one] = connected(all)
        return one
      }
      // One elsewhere has the id of its service, which can be the same as one here.
      if (kind === 'flab/conversation' && isThere({ connection, kind, id }))
        return get(
          `${pathOf('connections', connection, 'conversation')}?${new URLSearchParams({ id })}`,
        )
      const collection = collections[kind]
      if (collection) return get(pathOf(collection, id))
      if (kind.startsWith('flab/')) throw new Refusal(404, `Flab doesn’t know ${kind}.`)
      return get(pathOf(...recordsOf(kind), id))
    },

    entries: async (ref, which) => get(entriesOf(ref, which)),
    picture: (ref, id) => picture(ref.id, id),
    localPage: (address, conversation) =>
      post('local-pages', { address, ...(conversation && { conversation }) }, null),
    changes: (ref, turn) => {
      const path = pathOf('conversations', ref.id, 'changes')
      return get(turn === undefined ? path : `${path}?turn=${turn}`)
    },
    async news(ref, { after, agent }, signal) {
      const response = await send(entriesOf(ref, { since: after, agent }), { signal })
      return response.json().catch(() => {
        throw new NoReply()
      })
    },

    async list(kind, of) {
      if (kind === 'flab/ticket') {
        if (of) throw new Refusal(400, 'Flab doesn’t know which tickets belong to something.')
        const { rows } = await post('query', { query: { from: kind } }, null)
        return rows.map(({ ref, data }: { ref: Ref; data: object }) => ({ ref, ...data }))
      }
      if (kind === 'flab/connection') {
        // All that they have, and an answer that isn't older than so many seconds is good enough.
        if (of?.kind === 'flab/within')
          return connected(await post('agents/look', { within: Number(of.id) }, null))
        if (of?.kind === 'flab/conversation' && !isThere(of))
          return connected(await post('agents/of', { conversation: of.id }, null))
        if (of) throw new Refusal(400, 'Only a conversation here has something on a connection.')
        const names: { name: string; title: string }[] = await get('agents/connections')
        return names.map(({ name, title }) => ({ ref: connectionRef(name), title }))
      }
      if (kind === 'flab/automation') {
        if (of) throw new Refusal(400, 'Flab only lists everything that starts by itself.')
        return (await post('automations/look', {}, null)).sources
      }
      if (kind === 'flab/note') {
        if (of && of.kind !== 'flab/search')
          throw new Refusal(400, 'Flab lists all notes, or those with some words.')
        const search = of ? `?${new URLSearchParams({ q: of.id })}` : ''
        return (await get(`notes${search}`)).notes
      }
      if (kind === 'flab/kind') return (await get('records')).kinds
      if (kind === 'flab/action') {
        const about = of ? `?${new URLSearchParams({ kind: of.kind, id: of.id })}` : ''
        return (await get(`actions${about}`)).actions
      }
      if (!kind.startsWith('flab/')) {
        if (of) throw new Refusal(400, `Flab doesn’t know which ${kind} belong to something.`)
        return (await get(pathOf(...recordsOf(kind)))).records
      }
      const collection = collections[kind]
      if (!collection) throw new Refusal(404, `Flab doesn’t know ${kind}.`)
      const filter = of ? `?${new URLSearchParams({ [filterOf(of, kind)]: of.id })}` : ''
      return (await get(collection + filter))[collection]
    },

    query(query) {
      const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
      return post('query', { query, time_zone: timeZone }, null)
    },

    dayFile: () => get(`day-file?${here()}`),

    endOfDay: {
      read: () => get('end-of-day'),
      commands: (engine, product, place) =>
        get(
          `end-of-day/commands?${new URLSearchParams({ engine, place, ...(product && { product }) })}`,
        ),
      set: async (own) => {
        await post('end-of-day', own, null)
      },
      remove: async () => {
        await post('end-of-day/remove', {}, null)
      },
      start: (press, set_at) => post('end-of-day/start', { press, set_at }, null),
      dismiss: async (day) => {
        await post('end-of-day/dismiss', { day }, null)
      },
      dismissStart: async () => {
        await post('end-of-day/dismiss-start', {}, null)
      },
    },

    agentBlocks: {
      read: () => get('agent-blocks'),
      tell: async (on) => {
        await post('agent-blocks', { tell: on }, null)
      },
    },

    async act(requestedBy, action, target, values, agreed = false) {
      if (!action.startsWith('flab/')) {
        const body = { action, on: withoutRevision(target), values, agreed }
        const done = await change('actions', body, requestedBy)
        if (done.result !== 'done') return done
        if (done.value.result === 'asks') return done.value
        const { result, reason } = done.value
        return { result, ...(reason && { reason: sentence(reason) }) } as AddedActionResult
      }
      if (action === 'flab/work.create') {
        const { text, product, url } = values ?? {}
        const { kind, id } = target
        const source = { kind, id, ...(url && { url }) }
        const body = { text, ...(product && { product }), source }
        const done = await change('work', body, requestedBy)
        return done.result === 'done' ? { result: 'done' } : done
      }
      if (action === 'flab/factory.draft' && target.kind === 'flab/factory') {
        const { revision, text, base } = values ?? {}
        const body = { revision, text, base }
        try {
          await post(pathOf('factories', target.id, 'draft'), body, requestedBy)
          return { result: 'done' }
        } catch (error) {
          const isOutdated = error instanceof Refusal && error.status === 409
          return isOutdated ? { result: 'outdated', reason: error.message } : whyNot(error)
        }
      }
      const toWork = /^flab\/work\.(change|close|reopen)$/.exec(action)?.[1]
      if (toWork && target.kind === 'flab/work') {
        try {
          const body = toWork === 'change' ? await changesOf(values) : {}
          await post(pathOf('work', target.id, toWork), body, requestedBy)
          return { result: 'done' }
        } catch (error) {
          if (!(error instanceof Refusal && error.status === 409)) return whyNot(error)
          const { message: reason, revision } = error
          return { result: 'outdated', reason, ...(revision !== undefined && { revision }) }
        }
      }
      const step = /^flab\/run\.(answer|cancel|resume)$/.exec(action)?.[1]
      if (!step || target.kind !== 'flab/run')
        return { result: 'refused', reason: `Flab doesn’t know ${action}.` }
      const body = step === 'answer' ? answerOf(values) : {}
      const done = await change(pathOf('runs', target.id, step), body, requestedBy)
      return done.result === 'done' ? { result: 'done' } : done
    },

    readLine,

    async makeWork(work) {
      const done = await change('work', work, null)
      return done.result === 'done' ? { result: 'done', work: done.value } : done
    },

    async notes({ id }, before) {
      const which = new URLSearchParams({ versions: 'true' })
      if (before !== undefined) which.set('before', String(before))
      return get(`${pathOf('work', id, 'notes')}?${which}`)
    },

    async changeNotes(id, text, revision) {
      try {
        const notes = await post(pathOf('work', id, 'notes', 'change'), { text, revision }, null)
        return { result: 'done', notes }
      } catch (error) {
        const isOutdated = error instanceof Refusal && error.status === 409
        return isOutdated ? { result: 'outdated', reason: error.message } : whyNot(error)
      }
    },

    async allowNotes(id, allow) {
      try {
        const what = allow ? 'allow' : 'withdraw'
        return { result: 'done', notes: await post(pathOf('work', id, 'notes', what), {}, null) }
      } catch (error) {
        return whyNot(error)
      }
    },

    async setProductNotes(id, revision, product_notes) {
      try {
        const work = await post(pathOf('work', id, 'change'), { revision, product_notes }, null)
        return { result: 'done', work }
      } catch (error) {
        const isOutdated = error instanceof Refusal && error.status === 409
        return isOutdated ? { result: 'outdated', reason: error.message } : whyNot(error)
      }
    },

    async setLinks(id, revision, links) {
      try {
        const work = await post(pathOf('work', id, 'change'), { revision, links }, null)
        return { result: 'done', work }
      } catch (error) {
        const isOutdated = error instanceof Refusal && error.status === 409
        return isOutdated ? { result: 'outdated', reason: error.message } : whyNot(error)
      }
    },

    look: (look, signal) => post('branches/look', look, null, signal),
    runNotes: (wish) => post('runs/notes', wish, null),

    async start(run: NewRun): Promise<Started> {
      try {
        const { ref } = await post('runs', run, null)
        return { result: 'done', run: ref }
      } catch (error) {
        // A check is to be looked at again, which is something else than a no.
        if (run.of && error instanceof Refusal && error.status === 409) {
          return { result: 'outdated', reason: error.message }
        }
        return whyNot(error)
      }
    },

    async write(tool, write) {
      try {
        if (write.type === 'create') {
          const path = pathOf(...recordsOf(write.kind))
          const { ref, revision } = await post(path, { id: write.as, data: write.data }, tool)
          return { result: 'done', ref, revision }
        }
        const { ref, revision } = write
        const path = pathOf(...recordsOf(ref.kind), ref.id, write.type)
        const data = write.type === 'change' ? { data: write.data } : {}
        await post(path, { revision, ...data }, tool)
        return { result: 'done', ref: withoutRevision(ref), revision: revision + 1 }
      } catch (error) {
        const isOutdated = error instanceof Refusal && error.status === 409
        if (isOutdated && write.type !== 'create')
          return { result: 'outdated', reason: error.message }
        return whyNot(error)
      }
    },

    async publish(tool, { event, about, data }) {
      await post('events/publish', { event, about: withoutRevision(about), data }, tool)
    },

    published(after) {
      const query = new URLSearchParams({ limit: after === undefined ? '1' : '500' })
      if (after) query.set('after', after)
      return get(`events/published?${query}`)
    },

    events: async (name) => (await get(`events/published?${new URLSearchParams({ name })}`)).events,

    async load(tool, key) {
      const path = `${storeOf(tool)}?${new URLSearchParams({ key })}`
      const { value } = await (await send(path, {}, tool)).json()
      const now = value === undefined ? null : JSON.stringify(value)
      // Until Flab kept this, the browser did.
      const place = `tool ${tool} ${key}`
      const before = localStorage.getItem(place)
      if (before === null) return now
      const kept = now ?? (await store(tool, key, before, true))
      // Two texts of the same value can differ in their spaces.
      if (kept === JSON.stringify(JSON.parse(before))) localStorage.removeItem(place)
      return kept
    },

    save(tool, key, json) {
      const place = JSON.stringify([tool, key])
      const before = saving.get(place) ?? Promise.resolve()
      // The next one goes on also if this one failed, and only the caller hears of that.
      const done = before.then(() => store(tool, key, json, false))
      saving.set(
        place,
        done.catch(() => {}),
      )
      return done.then(() => {})
    },

    commands: {
      async run(tool, command, values, signal, { preview, onText } = {}) {
        if (onText) return follow(tool, command, { values, preview, follow: true }, signal, onText)
        const body = { values, preview }
        const done = await change(commandPath(tool, command, 'run'), body, tool, signal)
        if (done.result === 'done') return done.value
        return { result: done.result, reason: done.reason ?? gone }
      },
      async allow(tool, { command, content }, preview) {
        const body = { content, preview }
        const done = await change(commandPath(tool, command, 'allow'), body, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      async withdraw(tool, command, preview) {
        const of = preview === undefined ? '' : `?${new URLSearchParams({ preview })}`
        const done = await change(commandPath(tool, command, 'withdraw') + of, {}, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
    },

    links: {
      async allow(tool, server) {
        const done = await change(pathOf('tools', keyOf(tool), 'links', 'allow'), { server }, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      async withdraw(tool) {
        const done = await change(pathOf('tools', keyOf(tool), 'links', 'withdraw'), {}, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
    },

    talks: talksOf({
      get,
      post: (path, body) => post(path, body, null),
      give: async (path, body, signal) =>
        (await send(path, { method: 'POST', body, signal })).json(),
      follow: (path, signal) => send(path, { signal }),
      picture,
      pathOf,
    }),

    attention: {
      read: async () => (await get('attention')).conversations,
      attend: (id, fact) => post(pathOf('conversations', id, 'attention'), fact, null),
    },
    looksAt: (page, conversations) => post('looking', { page, conversations }, null),

    tools: () => get('tools'),
    workspaces: () => get('workspaces'),
    async openInWorkspace(workspace, key) {
      await keeping(pathOf('workspaces', workspace, 'open'), { key })
    },
    async useWorkspace(workspace, use) {
      await keeping(pathOf('workspaces', workspace, 'use'), { use })
    },
    async arrange(workspace, change) {
      await keeping(pathOf('workspaces', workspace, 'arrange'), change)
    },

    async newWorkspace(wanted) {
      const made = (await keeping('workspaces', wanted)) as { name: string }
      return made.name
    },
    async orderWorkspaces(change) {
      await keeping('workspaces-order', change)
    },
    async removeWorkspace(workspace, back) {
      await keeping(pathOf('workspaces', workspace, 'remove'), { back })
    },

    async setSettings(workspace, wanted) {
      await keeping(pathOf('workspaces', workspace, 'settings'), wanted)
    },

    workspaceFiles: {
      save: (workspace, edit) => post(pathOf('workspaces', workspace, 'file'), edit, null),
      history: (workspace) => get(`${pathOf('workspaces', workspace)}/history`),
    },

    saveFactory: (name, wanted, agree) =>
      post(pathOf('factories', name, 'save'), { ...wanted, agree }, null),

    async confirmNote(product, name, base) {
      await post(pathOf('notes', product, name, 'confirm'), { base }, null)
    },

    async saveNote(product, name, wanted, agree) {
      const path = pathOf('notes', product, name, 'save')
      const answer = (await post(path, { ...wanted, agree }, null)) as Edited & {
        warnings?: string[]
      }
      if (answer.result !== 'plan') return answer
      const notes = [...answer.plan.notes, ...(answer.warnings ?? [])]
      return { result: 'plan', plan: { ...answer.plan, notes } }
    },

    edits: {
      choices: () => get('panels'),
      draft: (tool) => get(pathOf('tools', tool, 'draft')),
      preview: (tool, draft) => post(pathOf('tools', tool, 'preview'), { draft }, null),
      previewOf: (tool, from) => post(pathOf('tools', tool, 'preview'), from, null),
      maker: () => get('tool-maker'),
      edit: (tool, edit, agree) => post(pathOf('tools', tool, 'edit'), { edit, agree }, null),
      changes: (tool) => get(pathOf('tools', tool, 'changes')),
      removed: () => get('removed-tools'),
    },

    added: {
      list: () => get('added'),
      change: (wish) => post('added', wish, null),
    },

    share: {
      list: () => get('share'),
      give: (wish) => post('share', wish, null),
    },

    ready: {
      state: () => get('ready'),
      folders: async (typed) => (await post('ready/folders', { typed }, null)).folders,
      chooseFolder: async (typed, signal) => {
        // It comes when the person is done, so what goes wrong by then is only in the body.
        const answer = await post('ready/choose-folder', { typed }, null, signal).catch((error) => {
          throw error instanceof Refusal ? error : new NoReply()
        })
        if (answer.error !== undefined) throw new Refusal(500, sentence(String(answer.error)))
        return answer.folder
      },
      look: (folder) => post('ready/look', { folder }, null),
      productAt: async (folder) => (await post('ready/product-at', { folder }, null)).product,
      change: (wish, agree) => post('ready/change', { wish, agree }, null),
      tryEngine: (name) => post('ready/engine', { name }, null),
      models: async () => (await get('engine-models')).engines,
      askModels: (name) => post('engine-models', { name }, null),
      set: (setting) => post('ready/setting', setting, null),
      menu: (add) => post('ready/menu', { add }, null),
      closeSteps: async () => {
        await post('ready/close-steps', {}, null)
      },
    },

    connections: {
      look: (seen, again) => post('connections/look', { seen, again }, null),
      question: (name) => get(pathOf('connections', name, 'question')),
      listed: async ({ connection, id }) =>
        (await get(`${pathOf('connections', connection, 'listed')}?${new URLSearchParams({ id })}`))
          .listed,
      async allow(name, { content }) {
        const done = await change(pathOf('connections', name, 'allow'), { content }, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      async withdraw(name) {
        const done = await change(pathOf('connections', name, 'withdraw'), {}, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      async allowIds(name, content, conversation) {
        const body = { content, conversation }
        const done = await change(pathOf('connections', name, 'ids', 'allow'), body, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      async withdrawIds(name) {
        const done = await change(pathOf('connections', name, 'ids', 'withdraw'), {}, null)
        return done.result === 'done' ? { result: 'done' } : done
      },
      all: () => get('connections'),
      wouldAllow: (name, { connection, base }) =>
        post(pathOf('connections', name, 'would-allow'), { connection, base }, null),
      save: (name, wanted: NewConnection, agree) =>
        post(pathOf('connections', name, 'save'), { ...wanted, agree }, null),
      mine: async (name, what: Mine) => {
        await post(pathOf('connections', name, 'mine'), what, null)
      },
      share: (name, share: Share, agree) =>
        post(pathOf('connections', name, 'share'), { ...share, agree }, null),
    },

    async history({ kind, id }) {
      const place = kind === 'flab/work' ? ['work'] : recordsOf(kind)
      return (await get(`${pathOf(...place, id)}/history`)).history
    },

    async where(tool, version, places) {
      const query = new URLSearchParams({ version, at: places.join(',') })
      return (await get(`${pathOf('tools', keyOf(tool), 'source')}?${query}`)).place
    },

    follow: (listener) =>
      followEvents(
        async (after, signal) => {
          live = false
          await access.tryAgain()
          if (access.key() === null) return
          const query = after === undefined ? '' : `?${new URLSearchParams({ after })}`
          const response = await send(`events${query}`, { signal }, null, true).catch((error) => {
            if (error instanceof Refusal && error.status === 401) return undefined
            throw error
          })
          live = response !== undefined
          return response
        },
        {
          ...listener,
          connection(now) {
            live = now === 'live'
            if (live) access.isBack()
            listener.connection(now)
          },
        },
      ),
  }
}

const gone = 'Flab stopped answering, so nobody knows how far the command came.'

/** Reads only as fast as the lines are taken. */
async function* linesOf(response: Response) {
  const reader = response.body?.pipeThrough(new TextDecoderStream()).getReader()
  let rest = ''
  try {
    while (reader) {
      const { done, value } = await reader.read()
      if (done) return
      const lines = (rest + value).split('\n')
      rest = lines.pop() ?? ''
      for (const line of lines) if (line) yield JSON.parse(line)
    }
  } finally {
    // Whoever stops reading ends the command too.
    void reader?.cancel().catch(() => {})
  }
}

const collections: Record<string, string> = {
  'flab/product': 'products',
  'flab/repository': 'repositories',
  'flab/work': 'work',
  'flab/run': 'runs',
  'flab/conversation': 'conversations',
  'flab/factory': 'factories',
}

const connectionRef = (name: string) =>
  ({ connection: name, kind: 'flab/connection', id: name }) as const

/** The core's answer about agents, one entry for each connection with its own. */
function connected({
  agents,
  connections,
}: {
  agents: AgentRow[]
  connections: (Omit<ConnectionAgents, 'ref' | 'agents'> & { name: string })[]
}) {
  return connections.map(({ name, ...about }) => ({
    ref: connectionRef(name),
    ...about,
    agents: agents.filter(({ ref }) => ref?.connection === name),
  }))
}

/** Ids come from tools too, so none of them can leave its place in the path. */
function pathOf(...parts: (string | undefined)[]) {
  return parts
    .map((part = '') => {
      if (part === '' || part === '.' || part === '..')
        throw new Refusal(404, 'There is no such thing.')
      return encodeURIComponent(part)
    })
    .join('/')
}

/** `which` is what the core takes in the address. What is missing isn't sent. */
function entriesOf(ref: Ref, which: object) {
  const { connection, kind, id } = ref
  if (kind !== 'flab/conversation')
    throw new Refusal(400, `Only a flab/conversation has entries, and ${kind} has none.`)
  const query = new URLSearchParams(isThere(ref) ? { id } : {})
  for (const [name, value] of Object.entries(which))
    if (value !== undefined) query.set(name, String(value))
  return isThere(ref)
    ? `${pathOf('connections', connection, 'entries')}?${query}`
    : `${pathOf('conversations', id, 'entries')}?${query}`
}

/** Where the things of a kind are that a tool added. */
const recordsOf = (kind: string) => ['records', ...twoParts(kind)]
const storeOf = (tool: string) => pathOf('stored', ...twoParts(tool))

function twoParts(name: string) {
  const parts = name.split('/')
  if (parts.length !== 2) throw new Refusal(404, `Flab doesn’t know ${name}.`)
  return parts
}

/** Where the person is, which says when a day begins. */
const here = () =>
  new URLSearchParams({ time_zone: Intl.DateTimeFormat().resolvedOptions().timeZone })

const withoutRevision = ({ connection, kind, id }: Ref) => ({ connection, kind, id })
const commandPath = (tool: string, command: string, what: string) =>
  pathOf('tools', keyOf(tool), 'commands', command, what)

const filterOf = (of: Ref, kind: string) =>
  // The work items of a work item are those below it.
  kind === 'flab/work' && of.kind === 'flab/work'
    ? 'part_of'
    : of.kind.slice(of.kind.indexOf('/') + 1)

function answerOf(values: ActionValues = {}) {
  const { question, answer, message } = values
  return { question, answer, ...(message ? { message } : {}) }
}

/** Flab says no before it does anything. When it fails, it may have done a part. */
function whyNot(error: unknown) {
  if (error instanceof Refusal && error.status < 500)
    return { result: 'refused', reason: error.message } as const
  const reason = error instanceof Refusal ? error.message : undefined
  return { result: 'unknown', reason } as const
}
