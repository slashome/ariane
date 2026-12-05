import { includeDescendantsFrom } from './descendants'

describe('includeDescendantsFrom', () => {
  it('lets the address force the sub-nodes on or off', () => {
    expect(includeDescendantsFrom('1', false)).toBe(true)
    expect(includeDescendantsFrom('0', true)).toBe(false)
  })

  it('falls back to the stored toggle without a usable value in the address', () => {
    expect(includeDescendantsFrom(null, true)).toBe(true)
    expect(includeDescendantsFrom(null, false)).toBe(false)
    expect(includeDescendantsFrom('yes', true)).toBe(true)
  })
})
