// For when the page can't start, so it needs nothing of the bundle. It takes a pass of this page, or
// the code of the link that opened it, along to the recovery screen: in a form, never in an address,
// and only once Flab has proved that it is there. See docs/decisions/0105-the-recovery-screen.md.
;(() => {
  // Read now, because the page takes it out of the address when it starts.
  const code = /^#sign-in=(.+)$/.exec(location.hash)?.[1]

  function send(name, value) {
    const form = document.createElement('form')
    form.method = 'post'
    form.action = '/recovery'
    const field = document.createElement('input')
    field.type = 'hidden'
    field.name = name
    field.value = value
    form.append(field)
    document.body.append(form)
    form.submit()
  }

  async function open(link, key) {
    let is = 'gone'
    for (const [name, secret] of Object.entries({ page_key: key, code })) {
      if (!secret) continue
      const flab = await globalThis.askFlab(secret)
      if (flab.is === 'here') return send(name, name === 'code' ? code : flab.pass)
      is = flab.is
    }
    const why = document.getElementById('why') ?? document.createElement('span')
    why.id = 'why'
    why.setAttribute('role', 'alert')
    why.textContent =
      is === 'gone'
        ? ' Flab isn’t answering. Start it again with flab serve, and press this again.'
        : ' This page isn’t signed in any more. Run flab open in a terminal.'
    link.after(why)
  }

  document.addEventListener('click', (event) => {
    const link = event.target.closest?.('#stuck a')
    if (!link || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey) return
    const key = localStorage.getItem('key')
    if (!key && !code) return
    event.preventDefault()
    void open(link, key)
  })
})()
