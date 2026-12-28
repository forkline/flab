/**
 * Whether this page is in Flab’s own window. The app puts `FlabApp/<version>` at the end of its user
 * agent. No browser does that, and a tool can't change what the page reads. It only changes words
 * here: nothing trusts it, and the server never looks at it.
 */
export const inApp = / FlabApp\/\d[\w.+-]*$/.test(navigator.userAgent)
