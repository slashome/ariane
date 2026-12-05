import { tabOf } from './node-tabs'

describe('tabOf', () => {
  it('opens the tab the address names, General otherwise', () => {
    expect(tabOf('sizes', false)).toBe('sizes')
    expect(tabOf(null, false)).toBe('general')
    expect(tabOf('nope', true)).toBe('general')
  })

  it('opens Roles only where the feature is on, and from the former Personas tab', () => {
    expect(tabOf('roles', true)).toBe('roles')
    expect(tabOf('personas', true)).toBe('roles')
    expect(tabOf('roles', false)).toBe('general')
  })
})
