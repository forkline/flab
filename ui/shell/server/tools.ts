import { readFileSync } from 'node:fs'
import { glob, readFile, watch } from 'node:fs/promises'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { dirname, extname, join, normalize } from 'node:path'
import type { Manifest } from '@forkline/flab-tool/protocol'
import type { Connect, Plugin } from 'vite'
import { parse } from 'yaml'

/** Runs first in the page of every tool, and says when somebody pressed something there. */
const first = readFileSync(new URL('first.js', import.meta.url), 'utf8')
/** Its name in the folder of every tool, where no file of the tool can take its place. */
const firstFile = 'flab-first.js'

/**
 * Serves the shell and its tools from one port, told apart by host name. The first folder has the
 * tools that come with Flab. The core serves those of a Flab repository, see `proxy.ts`. It has to do
 * the same as this:
 *
 * - `localhost` is the shell.
 * - `<random>.localhost` is one opened tool. A host of its own gives it a browser process of its
 *   own, so a stuck tool can't freeze anything else and closing it ends the process.
 */
export function serveTools(folders: string[]): Plugin {
  async function handle(req: IncomingMessage, res: ServerResponse, next: () => void) {
    const host = req.headers.host ?? ''
    const path = new URL(req.url ?? '/', 'http://localhost').pathname
    if (/^[\w-]+\.localhost(:\d+)?$/.test(host)) return serveFile(folders, host, path, res)
    if (path === '/tools.json') {
      res.setHeader('Content-Type', 'application/json')
      return res.end(JSON.stringify(await manifests(folders)))
    }
    res.setHeader('Content-Security-Policy', shellPolicy(host))
    res.setHeader('Origin-Agent-Cluster', '?1')
    next()
  }

  const middleware: Connect.NextHandleFunction = (req, res, next) =>
    void handle(req, res, next).catch(next)

  return {
    name: 'flab-tools',
    configurePreviewServer: (server) => void server.middlewares.use(middleware),
    configureServer(server) {
      server.middlewares.use(middleware)
      for (const folder of folders) {
        void onRebuild(folder, (tool) => server.ws.send('flab:tool-changed', { tool }))
      }
    },
  }
}

/** `frame-src` also stops a tool from navigating its own frame to another site with data in the URL. */
function shellPolicy(host: string) {
  const port = host.split(':')[1] ?? '80'
  // `img-src` is as the core has it. `blob:` is for pictures that the page got with its key.
  return [
    "default-src 'self'",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob:",
    `frame-src http://*.localhost:${port} http://localhost:${port}/local-page/`,
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join('; ')
}

/** No network at all, except loading the tool's own files. */
function toolPolicy(host: string, tool: string) {
  const own = `http://${host}/${tool}/`
  const port = host.split(':')[1] ?? '80'
  return [
    'sandbox allow-scripts',
    "default-src 'none'",
    `script-src ${own}`,
    `style-src ${own} 'unsafe-inline'`,
    `img-src ${own} data: blob:`,
    `font-src ${own} data:`,
    "base-uri 'none'",
    "form-action 'none'",
    `frame-ancestors http://localhost:${port}`,
  ].join('; ')
}

const contentTypes: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
}

async function serveFile(folders: string[], host: string, path: string, res: ServerResponse) {
  const [, tool = '', ...rest] = normalize(decodeURIComponent(path)).split('/')
  const file = rest.join('/') || 'index.html'
  res.setHeader('Content-Security-Policy', toolPolicy(host, tool))
  // CSP doesn't cover WebRTC, DNS lookups or connections opened ahead of a blocked navigation, and
  // a host name alone can carry data out. This header does. Chromium has it since version 152.
  res.setHeader('Connection-Allowlist', '(response-origin)')
  res.setHeader('Referrer-Policy', 'no-referrer')
  res.setHeader('X-Content-Type-Options', 'nosniff')
  // The sandboxed page has no origin, so its own module scripts count as cross-origin.
  res.setHeader('Access-Control-Allow-Origin', '*')
  if (file === firstFile) {
    res.setHeader('Content-Type', contentTypes['.js'] as string)
    return res.end(first)
  }
  for (const folder of folders) {
    try {
      const body = await readFile(join(folder, tool, 'dist', file))
      res.setHeader('Content-Type', contentTypes[extname(file)] ?? 'application/octet-stream')
      if (file !== 'index.html') return res.end(body)
      const page = body.toString().replace(/^\ufeff/, '')
      return res.end(`<!doctype html><script src="${firstFile}"></script>${page}`)
    } catch {
      // Not in this folder. Try the next one.
    }
  }
  res.statusCode = 404
  res.end()
}

async function manifests(folders: string[]): Promise<Manifest[]> {
  const found: Manifest[] = []
  for (const [index, cwd] of folders.entries()) {
    for await (const file of glob('*/extension.yaml', { cwd })) {
      const tool = parse(await readFile(join(cwd, file), 'utf8'))
      found.push({
        name: `${index === 0 ? 'flab' : 'local'}/${dirname(file)}`,
        title: tool.title,
        from: index === 0 ? 'flab' : 'repository',
        wide: tool.wide ?? false,
        talks: tool.talks ?? null,
        inputs: tool.inputs ?? {},
        selects: tool.selects ?? {},
        reads: tool.reads ?? [],
        writes: tool.writes ?? [],
        requests: tool.requests ?? [],
        events: tool.events ?? [],
        listens: tool.listens ?? [],
        // Only the core runs any.
        commands: {},
      })
    }
  }
  return found.sort((a, b) => a.name.localeCompare(b.name))
}

/** A build writes several files. Report it once they have settled. */
async function onRebuild(folder: string, report: (tool: string) => void) {
  const timers = new Map<string, NodeJS.Timeout>()
  for await (const { filename } of watch(folder, { recursive: true })) {
    const [tool = '', part] = filename?.split('/') ?? []
    if (part !== 'dist') continue
    clearTimeout(timers.get(tool))
    timers.set(
      tool,
      setTimeout(() => report(tool), 100),
    )
  }
}
