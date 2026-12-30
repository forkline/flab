import { inApp } from './app.ts'

/**
 * `Connection-Allowlist` keeps a tool offline, and browsers made from Chromium have it since 152. See
 * `docs/experiments/0003-frames-speed-and-network.md`. Only they say which Chromium they are.
 */
const { userAgentData } = navigator as Navigator & {
  userAgentData?: { brands: { brand: string; version: string }[] }
}
const chromium = Number(
  userAgentData?.brands.find(({ brand }) => brand === 'Chromium')?.version ?? 0,
)

/**
 * Whether the browser gives the keyboard to a page in a frame only within a few seconds of a press in
 * it. Chromium and WebKit do, and Firefox gives it whenever the page wants it. See
 * `docs/experiments/0092-was-it-pressed-in-the-preview.md`.
 */
export const guardsKeyboard = chromium > 0 || inApp

/**
 * Whether a tool can send nothing out of its frame. The window of Flab's own keeps tools offline by
 * itself.
 */
export const staysOffline = chromium >= 152 || inApp

export const browserName = /Firefox\//.test(navigator.userAgent) ? 'Firefox' : 'This browser'
