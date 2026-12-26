// Speaks the protocol without the library, so tests can send whatever they want through `port`.
window.received = []
addEventListener('message', ({ data, ports: [port] }) => {
  window.start = data
  window.port = port
  port.onmessage = ({ data }) => {
    if (data.type === 'ping') port.postMessage({ type: 'alive' })
    else window.received.push(data)
  }
  port.postMessage({ type: 'alive' })
})

let lastId = 0
window.ask = async (request) => {
  const id = ++lastId
  window.port.postMessage({ id, ...request })
  for (;;) {
    const answer = window.received.find((message) => message.id === id)
    if (answer) return answer
    await new Promise((resolve) => setTimeout(resolve, 5))
  }
}
