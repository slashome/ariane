import { makeItem } from '@/shared/api'
import { nodeCounts } from './node-counts'

describe('nodeCounts', () => {
  const items = [
    makeItem({ node: 'hermes', id: 'T1' }),
    makeItem({ node: 'hermes/courier', id: 'T2' }),
    makeItem({ node: 'hermes/courier', id: 'T3', archived: true }),
  ]
  const paths = ['', 'hermes', 'hermes/courier']

  it('counts a node alone, or with its sub-nodes, following the toggles', () => {
    const count = (includeArchived: boolean, includeDescendants: boolean) =>
      Object.fromEntries(nodeCounts(items, paths, { includeArchived, includeDescendants }))
    expect(count(false, false)).toEqual({ '': 0, hermes: 1, 'hermes/courier': 1 })
    expect(count(false, true)).toEqual({ '': 2, hermes: 2, 'hermes/courier': 1 })
    expect(count(true, true)).toEqual({ '': 3, hermes: 3, 'hermes/courier': 2 })
  })
})
