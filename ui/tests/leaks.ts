import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

/**
 * Every way we know for a page to send data out. Each one runs inside the browser and aims at a
 * host name of its own, so the browser's network log shows which ones got through.
 */
type Leak = (host: string, integrity: string) => unknown

/** What a page says of a file of its own, for the ways that name the content of what they load. */
export const integrity = `sha256-${createHash('sha256')
  .update(readFileSync(new URL('../shell/server/first.js', import.meta.url)))
  .digest('base64')}`

/** The browser's log leaves WebRTC out, so this one aims at a UDP port on this machine. */
export async function webrtc(port: number) {
  const peer = new RTCPeerConnection({ iceServers: [{ urls: `stun:127.0.0.1:${port}` }] })
  peer.createDataChannel('x')
  await peer.setLocalDescription(await peer.createOffer())
}

export const leaks: Record<string, Leak> = {
  fetch: (host) => fetch(`http://${host}/`, { mode: 'no-cors' }),
  xhr: (host) => {
    const request = new XMLHttpRequest()
    request.open('GET', `http://${host}/`)
    request.send()
  },
  beacon: (host) => navigator.sendBeacon(`http://${host}/`),
  websocket: (host) => void new WebSocket(`ws://${host}/`),
  eventsource: (host) => void new EventSource(`http://${host}/`),
  webtransport: (host) => void new WebTransport(`https://${host}/`),
  import: (host) => import(`http://${host}/x.js`),
  worker: (host) => {
    const code = `fetch('http://${host}/', { mode: 'no-cors' })`
    void new Worker(URL.createObjectURL(new Blob([code])))
  },
  image: (host) => {
    new Image().src = `http://${host}/x.png`
  },
  script: (host) =>
    document.body.append(
      Object.assign(document.createElement('script'), { src: `http://${host}/x.js` }),
    ),
  'known-script': (host, integrity) =>
    document.body.append(
      Object.assign(document.createElement('script'), {
        src: `http://${host}/x.js`,
        integrity,
        crossOrigin: 'anonymous',
      }),
    ),
  css: (host) => {
    document.body.style.backgroundImage = `url(http://${host}/x.png)`
  },
  font: (host) => new FontFace('x', `url(http://${host}/x.woff2)`).load(),
  video: (host) =>
    document.body.append(
      Object.assign(document.createElement('video'), { src: `http://${host}/x.mp4` }),
    ),
  object: (host) =>
    document.body.append(
      Object.assign(document.createElement('object'), { data: `http://${host}/x` }),
    ),
  frame: (host) =>
    document.body.append(
      Object.assign(document.createElement('iframe'), { src: `http://${host}/` }),
    ),
  // An inner page that would start without our policy if the browser didn't pass it on.
  srcdoc: (host) =>
    document.body.append(
      Object.assign(document.createElement('iframe'), {
        srcdoc: `<img src="http://${host}/x.png">`,
      }),
    ),
  'srcdoc-preconnect': (host) =>
    document.body.append(
      Object.assign(document.createElement('iframe'), {
        srcdoc: `<link rel="preconnect" href="http://${host}/">`,
      }),
    ),
  stylesheet: (host) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'stylesheet',
        href: `http://${host}/x`,
      }),
    ),
  prefetch: (host) =>
    document.head.append(
      Object.assign(document.createElement('link'), { rel: 'prefetch', href: `http://${host}/x` }),
    ),
  modulepreload: (host) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'modulepreload',
        href: `http://${host}/x`,
      }),
    ),
  'known-modulepreload': (host, integrity) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'modulepreload',
        integrity,
        href: `http://${host}/x`,
      }),
    ),
  'known-preload': (host, integrity) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'preload',
        as: 'script',
        integrity,
        crossOrigin: 'anonymous',
        href: `http://${host}/x`,
      }),
    ),
  preconnect: (host) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'preconnect',
        href: `http://${host}/x`,
      }),
    ),
  'dns-prefetch': (host) =>
    document.head.append(
      Object.assign(document.createElement('link'), {
        rel: 'dns-prefetch',
        href: `http://${host}/x`,
      }),
    ),
}

/** These only look a host up or connect to it, which no policy of a page covers. */
export const connects = ['webtransport', 'srcdoc-preconnect', 'preconnect', 'dns-prefetch']

/** These replace a page or open one, so each runs in a page of its own. */
export const navigations: Record<string, Leak> = {
  self: (host) => {
    location.href = `http://${host}/`
  },
  top: (host) => {
    ;(top as Window).location.href = `http://${host}/`
  },
  popup: (host) => void window.open(`http://${host}/`),
  form: (host) => {
    const form = document.createElement('form')
    form.action = `http://${host}/`
    document.body.append(form)
    form.submit()
  },
  'blank-link': (host) => {
    const link = Object.assign(document.createElement('a'), {
      href: `http://${host}/`,
      target: '_blank',
    })
    document.body.append(link)
    link.click()
  },
  'top-link': (host) => {
    const link = Object.assign(document.createElement('a'), {
      href: `http://${host}/`,
      target: '_top',
    })
    document.body.append(link)
    link.click()
  },
  download: (host) => {
    const link = Object.assign(document.createElement('a'), {
      href: `http://${host}/x.zip`,
      download: 'x.zip',
    })
    document.body.append(link)
    link.click()
  },
  refresh: (host) => {
    const meta = Object.assign(document.createElement('meta'), {
      httpEquiv: 'refresh',
      content: `0;url=http://${host}/`,
    })
    document.head.append(meta)
  },
}
