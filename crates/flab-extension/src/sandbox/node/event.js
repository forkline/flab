// `Event` and `CustomEvent`, for `EventTarget`.
class Event {
  #cancelable
  #prevented = false
  constructor(type, options = {}) {
    if (arguments.length === 0) throw new TypeError('The "type" argument must be specified')
    this.type = String(type)
    this.bubbles = !!options?.bubbles
    this.#cancelable = !!options?.cancelable
    this.composed = !!options?.composed
    this.target = null
    // Set while it is sent on, by `dispatchEvent`.
    this.eventPhase = 0
    this.timeStamp = performance.now()
  }
  get cancelable() {
    return this.#cancelable
  }
  get defaultPrevented() {
    return this.#prevented
  }
  get currentTarget() {
    return this.target
  }
  composedPath() {
    return this.eventPhase ? [this.target] : []
  }
  preventDefault() {
    if (this.#cancelable) this.#prevented = true
  }
  stopPropagation() {}
  stopImmediatePropagation() {
    this.stopped = true
  }
}
class CustomEvent extends Event {
  constructor(type, options) {
    super(...arguments)
    this.detail = options?.detail ?? null
  }
}
flab.hide(Event)
module.exports = { Event, CustomEvent }
