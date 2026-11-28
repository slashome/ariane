import '@testing-library/jest-dom/vitest'

if (typeof Element !== 'undefined') {
  Element.prototype.hasPointerCapture ??= () => false
  Element.prototype.releasePointerCapture ??= () => undefined
  Element.prototype.scrollIntoView ??= () => undefined
}

afterEach(() => {
  localStorage.clear()
})
