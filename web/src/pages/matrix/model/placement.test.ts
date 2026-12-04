import { describe, expect, it } from 'vitest'
import { makeItem, type Estimate, type Item, type MatrixColumns, type NodeSummary, type Schema } from '@/shared/api'
import { cellId, isQuickWin, parseCellId, placeItems, sharedColumns } from './placement'

const schema = {
  keys: [
    { name: 'size', type: 'size', values: [1, 2, 3, 5, 8, 13] },
    { name: 'impact', type: 'enum', values: ['low', 'medium', 'high'] },
  ],
} as unknown as Schema

function columnsOf(week: number): MatrixColumns {
  return {
    carrier: null,
    week_hours: week,
    quick_win_columns: 2,
    columns: [
      { label: '≤ 1 week', weeks: 1, hours: week },
      { label: '≤ 2 weeks', weeks: 2, hours: 2 * week },
      { label: '≤ 1 month', weeks: 4, hours: 4 * week },
      { label: '≤ 1 quarter', weeks: 13, hours: 13 * week },
      { label: 'more', weeks: null, hours: null },
    ],
  }
}

function hours(hours: number, remaining = hours): Estimate {
  return { hours, remaining_hours: remaining, test_hours: 0, remaining_test_hours: 0, tester: 'owner', basis: 'tasks', size: null, parts: 1, guessed: 0 }
}

function unit(overrides: Partial<Item>): Item {
  return makeItem({ node: 'game', impact: 'high', estimate: hours(12), ...overrides })
}

const nodes: NodeSummary[] = [
  { path: 'game', items: 1, workflow: [], matrix: columnsOf(40) },
  { path: 'site', items: 1, workflow: [], matrix: columnsOf(40) },
  { path: 'other', items: 1, workflow: [], matrix: columnsOf(10) },
]

const items = [
  unit({ id: 'E1', kind: 'epic', estimate: hours(600, 100) }),
  unit({ id: 'S1', kind: 'story', parent: 'game#E1', epic: 'game#E1', impact: 'low' }),
  unit({ id: 'T1', kind: 'task', parent: 'game#S1', epic: 'game#E1', impact: 'low' }),
  unit({ id: 'S2', kind: 'story', impact: null, estimate: hours(50) }),
  unit({ id: 'T2', kind: 'task', parent: 'game#S2' }),
  unit({ id: 'T3', kind: 'task' }),
  unit({ id: 'T4', kind: 'task', category: 'done', status: 'done', impact: 'low', estimate: hours(30, 0) }),
  unit({ id: 'R1', kind: 'reflexion', estimate: null }),
]

describe('placeItems', () => {
  it('orders impact from high to low and takes the columns of the nodes shown', () => {
    const matrix = placeItems(items, nodes, schema, false)
    expect(matrix.impacts).toEqual(['high', 'medium', 'low'])
    expect(matrix.columns.map((column) => column.hours)).toEqual([40, 80, 160, 520, null])
  })

  it('places epics and the work outside any epic by their hours left, the rest of the work through them', () => {
    const matrix = placeItems(items, nodes, schema, false)
    expect(matrix.cells.get(cellId('high', 0))?.map((entry) => entry.id)).toEqual(['T3'])
    expect(matrix.cells.get(cellId('high', 2))?.map((entry) => entry.id)).toEqual(['E1'])
    expect(matrix.unestimated.map((entry) => entry.id)).toEqual(['S2'])
    expect(matrix.cells.get(cellId('low', 0))).toBeUndefined()
  })

  it('shows closed units only when asked, by their whole hours', () => {
    const matrix = placeItems(items, nodes, schema, true)
    expect(matrix.cells.get(cellId('low', 0))?.map((entry) => entry.id)).toEqual(['T4'])
    expect(matrix.cells.get(cellId('high', 4))?.map((entry) => entry.id)).toEqual(['E1'])
  })

  it('marks the two smallest columns of high impact as quick wins and round-trips cell ids', () => {
    const matrix = placeItems(items, nodes, schema, false)
    expect(isQuickWin(matrix, 'high', 1)).toBe(true)
    expect(isQuickWin(matrix, 'high', 2)).toBe(false)
    expect(isQuickWin(matrix, 'medium', 0)).toBe(false)
    expect(parseCellId(cellId('medium', 3))).toEqual({ impact: 'medium', column: 3 })
    expect(parseCellId('tray')).toBeNull()
  })

  it('gives the columns their hours only when every node shown counts a week alike', () => {
    expect(sharedColumns(nodes, [unit({ node: 'game' }), unit({ node: 'site' })])?.week_hours).toBe(40)
    expect(sharedColumns(nodes, [unit({ node: 'game' }), unit({ node: 'other' })])).toBeNull()
    const mixed = placeItems([unit({ id: 'T1', node: 'game' }), unit({ id: 'T2', node: 'other', estimate: hours(15) })], nodes, schema, false)
    expect(mixed.columns.map((column) => column.hours)).toEqual([null, null, null, null, null])
    expect(mixed.cells.get(cellId('high', 0))?.map((entry) => entry.id)).toEqual(['T1'])
    expect(mixed.cells.get(cellId('high', 1))?.map((entry) => entry.id)).toEqual(['T2'])
  })
})
