import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'

// A shared CI runner can be several times slower than a developer machine; the default one
// second of waiting for the screen to catch up made correct tests fail there.
configure({ asyncUtilTimeout: 5000 })

// jsdom does not implement pointer capture, so setPointerCapture is a no-op and a pointerup on
// the captured element throws "No active pointer". Tracking the captured ids makes the drag
// tests behave like a browser, where the capture stays until the pointer is released.
const capturedPointers = new WeakMap<EventTarget, Set<number>>()
Element.prototype.setPointerCapture = function setPointerCapture(pointerId: number) {
  let ids = capturedPointers.get(this)
  if (ids === undefined) {
    ids = new Set()
    capturedPointers.set(this, ids)
  }
  ids.add(pointerId)
}
Element.prototype.releasePointerCapture = function releasePointerCapture(pointerId: number) {
  capturedPointers.get(this)?.delete(pointerId)
}
Element.prototype.hasPointerCapture = function hasPointerCapture(pointerId: number) {
  return capturedPointers.get(this)?.has(pointerId) ?? false
}

// jsdom leaves HTMLMediaElement.play unimplemented and reports it as an unhandled error; a
// muted, autoplaying camera preview resolves in a real browser, so the stub resolves too.
HTMLMediaElement.prototype.play = function play() {
  return Promise.resolve()
}
HTMLMediaElement.prototype.pause = function pause() {
  // jsdom has no media to pause; the stub keeps the call from reporting as unimplemented.
}

afterEach(cleanup)
