declare global {
  interface Window {
    /** The browser's own `checkVisibility`, where the page no longer has it. */
    visibleToTests?: Element['checkVisibility']
  }
}

/**
 * What the oldest WebKitGTK that the desktop app runs with, 2.42, doesn't have, of what Chromium
 * and Playwright's WebKit have. The latter is far newer than any that a system has, so without
 * this no test would miss one of these. It runs in the page and in each tool, before their code.
 * See `docs/experiments/0086-what-the-oldest-webkitgtk-lacks.md`.
 */
export function asOldest() {
  // The tests themselves go on seeing as before, for what a person can see.
  window.visibleToTests ??= Element.prototype.checkVisibility
  const lacking: [object, string][] = [
    // Not in any version of WebKitGTK.
    [window, 'requestIdleCallback'],
    [window, 'cancelIdleCallback'],
    // Since 2.44.
    [Element.prototype, 'checkVisibility'],
    [AbortSignal, 'any'],
    [Map, 'groupBy'],
    [Object, 'groupBy'],
    // Since 2.46.
    [URL, 'parse'],
  ]
  for (const [owner, name] of lacking) Reflect.deleteProperty(owner, name)
}
