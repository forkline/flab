import { type IncomingMessage, request, type ServerResponse } from 'node:http'
import type { Plugin } from 'vite'

/** The host of a frame with a tool from the Flab repository. The core makes the last part of it. */
const signed = /^(\w+-[0-9a-f]{32})\.localhost:\d+$/

/**
 * Passes `/api` and `/local-page` on to a running `flab serve`, so that the page can be developed with real runs. The
 * same for the tools of its Flab repository, which only the core can build.
 *
 * The core only answers its own page, and sees that from `Host` and `Origin`. So this replaces them,
 * and makes the same check first, for the development page. Otherwise any web page you visit could
 * use this server to get around the core's check.
 */
export function passOn(target: string): Plugin {
  const flab = new URL(target)
  const [host, origin] = [`localhost:${flab.port}`, `http://localhost:${flab.port}`]

  function handle(req: IncomingMessage, res: ServerResponse, next: () => void) {
    const port = req.socket.localPort
    const own = `localhost:${port}`
    const frame = signed.exec(req.headers.host ?? '')?.[1]
    // Only the core makes such a host: for the person's own tools, and those of somebody else.
    if (frame) {
      return pass(req, res, { host: `${frame}.${host}` }, own)
    }
    // Any other frame only gets files, and those are here.
    const isFrame = /^[\w-]+\.localhost(:\d+)?$/.test(req.headers.host ?? '')
    const isPassed = ['/api/', '/local-page/'].some((path) => req.url?.startsWith(path))
    if (isFrame || !isPassed) return next()
    const from = req.headers.origin
    if (req.headers.host !== own || (from !== undefined && from !== `http://${own}`)) {
      return refuse(res, 403, 'this web page may not use Flab')
    }
    pass(req, res, { host, ...(from === undefined ? {} : { origin }) }, own)
  }

  function pass(
    req: IncomingMessage,
    res: ServerResponse,
    replaced: { host: string; origin?: string },
    own: string,
  ) {
    const headers = { ...req.headers, ...replaced }
    const { hostname } = flab
    const options = { host: hostname, port: flab.port, path: req.url, method: req.method, headers }
    const passed = request(options, (answer) => {
      // The policy of a tool names the address of its files and of the page, which are here now.
      const policy = String(answer.headers['content-security-policy'] ?? '').replaceAll(host, own)
      const more = policy ? { 'content-security-policy': policy } : {}
      res.writeHead(answer.statusCode ?? 502, { ...answer.headers, ...more })
      // Without waiting for more, because events arrive one by one.
      res.flushHeaders()
      answer.pipe(res)
      answer.on('error', () => res.destroy())
    })
    // Like a core that isn't there: the connection breaks, and nobody gets an answer.
    passed.on('error', () => res.destroy())
    res.on('close', () => passed.destroy())
    req.pipe(passed)
  }

  return {
    name: 'flab-api',
    configureServer: (server) => void server.middlewares.use(handle),
  }
}

function refuse(res: ServerResponse, status: number, error: string) {
  res.writeHead(status, { 'Content-Type': 'application/json' })
  res.end(JSON.stringify({ error }))
}
