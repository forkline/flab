/**
 * The folder that this window was opened on: `#folder/<encodeURIComponent(path)>`, which the app
 * opens for `flab <folder>`. It belongs to this window, so it is kept where a reload finds it and
 * another window doesn't. Anybody can write an address, so a folder from one is only asked about,
 * and put into a field. See `docs/decisions/0102-first-start-without-a-tour.md`.
 */

/** The folder that hasn't become the window's product yet. */
const waiting = 'folder'
/** Set in a window that was opened on a folder. Its title then says the product. */
const about = 'about a folder'

export interface Wanted {
  path: string
  /** Setup was already opened for it, so it isn't opened again. */
  led: boolean
}

function kept(): Wanted | undefined {
  try {
    const { path, led } = JSON.parse(sessionStorage.getItem(waiting) ?? 'null') ?? {}
    if (typeof path === 'string') return { path, led: led === true }
  } catch {
    // Something else wrote there.
  }
}

let wanted = $state.raw<Wanted | undefined>(kept())
let isAbout = $state(sessionStorage.getItem(about) !== null)

function keep(next: Wanted | undefined) {
  wanted = next
  if (next) sessionStorage.setItem(waiting, JSON.stringify(next))
  else sessionStorage.removeItem(waiting)
}

export const openedFolder = {
  get wanted() {
    return wanted
  },
  get isAbout() {
    return isAbout
  },
  /** Setup is open for it. */
  led(one: Wanted) {
    if (wanted === one) keep({ ...one, led: true })
  },
  /** It became the window's product, or the person chose something else. */
  settled() {
    keep(undefined)
  },
}

/** A folder as an address writes it, or nothing if that isn't one. */
export function readFolder(written: string) {
  let folder = ''
  try {
    folder = decodeURIComponent(written)
  } catch {
    // Not an address that says a folder.
  }
  return folder.length <= 4096 && !/\p{Cc}/u.test(folder) ? folder : ''
}

/**
 * Takes the folder out of the address, so that a reload doesn't undo what the person chose since.
 * The window then shows Work, where the product is chosen.
 */
function takeFolder() {
  const written = /^#folder\/(.*)$/s.exec(location.hash)?.[1]
  if (written === undefined) return
  history.replaceState(null, '', '#work')
  const path = readFolder(written)
  if (!path) return
  isAbout = true
  sessionStorage.setItem(about, 'yes')
  keep({ path, led: false })
}

// Before the page is there, so that it never sees this address.
takeFolder()
addEventListener('hashchange', takeFolder)
