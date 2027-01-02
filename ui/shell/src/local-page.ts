/**
 * Which addresses open beside the conversation: the page of a server on this computer. The core reads
 * the address once more (`crates/flab-core/src/http/local_pages.rs`), and a policy can name only these.
 */
export function isLocal(url: URL) {
  const { protocol, hostname, username, password } = url
  if (protocol !== 'http:' || username || password) return false
  return (
    ['localhost', '127.0.0.1', '0.0.0.0'].includes(hostname) ||
    /^([a-z0-9_-]+\.)+localhost$/.test(hostname)
  )
}

/** How wide the page believes that the screen is. */
export const widths = { phone: 390, desktop: 1280 } as const
