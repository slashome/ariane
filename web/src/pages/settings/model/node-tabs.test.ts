import { tabOf } from './node-tabs'

describe('tabOf', () => {
  it('opens the tab the address names, General otherwise', () => {
    expect(tabOf('sizes', false)).toBe('sizes')
    expect(tabOf(null, false)).toBe('general')
    expect(tabOf('nope', true)).toBe('general')
  })

  it('opens Personas only where the feature is on', () => {
    expect(tabOf('personas', true)).toBe('personas')
    expect(tabOf('personas', false)).toBe('general')
  })
})
