import type { Item } from '@/shared/api'
import { changesFor, isClosed, isWorkItem } from './categories'

const item: Item = {
  node: 'game',
  id: 'T001',
  title: 'Forge',
  kind: 'task',
  archived: false,
  status: 'a-faire',
  category: 'todo',
  size: 3,
  impact: null,
  priority: null,
  rank: null,
  created: null,
  closed: null,
  reference: null,
  type: null,
  roles: [],
  personas: [],
  release: null,
  effective_release: null,
  estimate: null,
  parent: null,
  epic: null,
  depends_on: [],
  external: [],
  branches: [],
  pull_requests: [],
  waiting_for: [],
  waiting_on: null,
  waiting_since: null,
  claimed_by: null,
  touches: [],
  excludes: [],
  history: [],
  version: 1,
  path: 'tree/game/tasks/T001.md',
}

describe('item model', () => {
  it('records the current value as `from` for every changed field only', () => {
    expect(changesFor(item, { size: 1, impact: 'high' })).toEqual({
      size: { from: 3, to: 1 },
      impact: { from: null, to: 'high' },
    })
    expect(changesFor(item, { size: 3 })).toEqual({})
  })

  it('compares lists by value and treats an empty list as no value', () => {
    const waiting = { ...item, waiting_for: ['apollo'] }
    expect(changesFor(waiting, { waiting_for: ['apollo'] })).toEqual({})
    expect(changesFor(waiting, { waiting_for: ['apollo', 'pythia'] })).toEqual({
      waiting_for: { from: ['apollo'], to: ['apollo', 'pythia'] },
    })
    expect(changesFor(item, { waiting_for: [] })).toEqual({})
  })

  it('tells closed categories and work items apart', () => {
    expect(isClosed('done')).toBe(true)
    expect(isClosed('dropped')).toBe(true)
    expect(isClosed('blocked')).toBe(false)
    expect(isWorkItem(item)).toBe(true)
    expect(isWorkItem({ ...item, kind: 'reflexion' })).toBe(false)
  })
})
