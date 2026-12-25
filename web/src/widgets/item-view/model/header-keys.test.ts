import { customEntries, refsOf } from './header-keys'

describe('header keys', () => {
  it('keeps the custom keys, lists joined', () => {
    expect(customEntries({ ariane: 2, id: 'T1', mod: 'Takedowns', tests: ['a', 'b'] })).toEqual([
      ['mod', 'Takedowns'],
      ['tests', 'a, b'],
    ])
    expect(customEntries(null)).toEqual([])
  })

  it('leaves out the keys of a claim, which the page shows on their own', () => {
    expect(customEntries({ claimed_by: 'apollo', touches: ['src/api/'], excludes: ['T2'], mod: 'Forge' })).toEqual([['mod', 'Forge']])
  })

  it('reads refs as strings', () => {
    expect(refsOf({ refs: ['ADR-0008', 12] })).toEqual(['ADR-0008', '12'])
    expect(refsOf({ refs: 'x' })).toEqual([])
  })
})
