// Asks whoever has this port whether it is Flab. The page does that before it sends anything that is
// worth something, because another program can take the port while Flab isn't running. See
// docs/decisions/0027-signing-in-a-page.md. It needs nothing of the bundle, so that the way to the
// recovery screen can use it when the page can't start.
;(() => {
  const encoder = new TextEncoder()
  const hex = (bytes) =>
    Array.from(new Uint8Array(bytes), (byte) => byte.toString(16).padStart(2, '0')).join('')
  /** A lost question is asked again later, so this only ends the wait for a silent program. */
  const patience = 10_000

  /** `secret` is the key of this page, or the code of a link. Neither of them is sent. */
  globalThis.askFlab = async (secret, port = location.port) => {
    try {
      const algorithm = { name: 'HMAC', hash: 'SHA-256' }
      const bytes = encoder.encode(secret)
      const key = await crypto.subtle.importKey('raw', bytes, algorithm, false, ['sign'])
      // The same as `sign` in crates/flab-core/src/secret.rs.
      const sign = async (...words) =>
        hex(await crypto.subtle.sign('HMAC', key, encoder.encode(words.join('\n'))))
      const number = hex(crypto.getRandomValues(new Uint8Array(32)))
      const response = await fetch('/api/here', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ number, asks: await sign('is Flab here?', port, number) }),
        // Browsers keep connections, and use those of requests without credentials for nothing else.
        // So a stranger that gave up the port, but not its connection to this page, gets no more
        // than questions, also if it asks Flab for the answer.
        credentials: 'omit',
        cache: 'no-store',
        redirect: 'error',
        signal: AbortSignal.timeout(patience),
      })
      const { start, answer, known } = await response.json()
      if (response.status === 401 && known === false) return { is: 'unknown' }
      if (answer !== (await sign('Flab is here', port, number, start))) return { is: 'gone' }
      return { is: 'here', pass: await sign('pass of a Flab page', port, start) }
    } catch {
      // Nobody is there, or something that doesn't speak like Flab.
      return { is: 'gone' }
    }
  }
})()
