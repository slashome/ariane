import { applyAppearance } from '../lib/apply-appearance'
import { readAppearance, resolveAppearance, setAppearance } from './appearance'

describe('appearance', () => {
  it('follows the system unless light, dark or CRT is chosen', () => {
    expect(resolveAppearance('system', true)).toBe('dark')
    expect(resolveAppearance('system', false)).toBe('light')
    expect(resolveAppearance('light', true)).toBe('light')
    expect(resolveAppearance('dark', false)).toBe('dark')
    expect(resolveAppearance('crt', false)).toBe('crt')
    expect(resolveAppearance('crt', true)).toBe('crt')
  })

  it('never resolves the system to CRT', () => {
    expect([resolveAppearance('system', true), resolveAppearance('system', false)]).not.toContain('crt')
  })

  it('remembers the choice in the browser, the system by default', () => {
    localStorage.removeItem('ariane.appearance')
    expect(readAppearance()).toBe('system')
    setAppearance('dark')
    expect(readAppearance()).toBe('dark')
    setAppearance('crt')
    expect(readAppearance()).toBe('crt')
    localStorage.setItem('ariane.appearance', 'neon')
    expect(readAppearance()).toBe('system')
  })
})

describe('applyAppearance', () => {
  it('marks the root with the appearance and a dark color scheme for CRT', () => {
    const root = document.documentElement
    applyAppearance('light')
    expect(root.dataset.appearance).toBe('light')
    expect(root.style.colorScheme).toBe('light')
    applyAppearance('crt')
    expect(root.dataset.appearance).toBe('crt')
    expect(root.style.colorScheme).toBe('dark')
    applyAppearance('dark')
    expect(root.dataset.appearance).toBe('dark')
    expect(root.style.colorScheme).toBe('dark')
  })
})
