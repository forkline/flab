/** Theme files, read by `server/themes.ts`. */
/** Flab's own workspaces, read by `server/workspaces.ts`. */
declare module '*?workspace' {
  const layout: import('./api.ts').FileWorkspace
  export default layout
}
declare module '*.yaml' {
  const style: import('./theme-file.ts').ThemeStyle
  export default style
}

/** From `public/here.js`, which `index.html` loads first. `pass` counts until this `flab serve` ends. */
declare var askFlab: (
  secret: string,
  port?: string,
) => Promise<{ is: 'here'; pass: string } | { is: 'unknown' } | { is: 'gone' }>

interface ImportMetaEnv {
  /** Where Flab itself is, if the development server passes requests on to it. */
  readonly FLAB_PORT: string | null
}
