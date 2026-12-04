import { describe, expect, it } from 'vitest'
import { makeItem, type Estimate, type MatrixColumns } from '@/shared/api'
import { isMatrixUnit, isQuickWin, matrixColumn } from './matrix'

function hours(hours: number, remaining = hours): Estimate {
  return { hours, remaining_hours: remaining, test_hours: 0, remaining_test_hours: 0, tester: 'owner', basis: 'tasks', size: null, parts: 1, guessed: 0 }
}

const columns: MatrixColumns = {
  carrier: 'p',
  week_hours: 20,
  quick_win_columns: 2,
  columns: [
    { label: '≤ 1 week', weeks: 1, hours: 20 },
    { label: '≤ 2 weeks', weeks: 2, hours: 40 },
    { label: '≤ 1 month', weeks: 4, hours: 80 },
    { label: '≤ 1 quarter', weeks: 13, hours: 260 },
    { label: 'more', weeks: null, hours: null },
  ],
}

describe('the units the matrix places', () => {
  it('places epics, stories without epic and tasks without story, never what an epic or a story already carries', () => {
    expect(isMatrixUnit(makeItem({ kind: 'epic' }))).toBe(true)
    expect(isMatrixUnit(makeItem({ kind: 'story', epic: null }))).toBe(true)
    expect(isMatrixUnit(makeItem({ kind: 'story', epic: 'p#E1', parent: 'p#E1' }))).toBe(false)
    expect(isMatrixUnit(makeItem({ kind: 'task', parent: null }))).toBe(true)
    expect(isMatrixUnit(makeItem({ kind: 'task', parent: 'p#S1', epic: null }))).toBe(false)
    expect(isMatrixUnit(makeItem({ kind: 'task', parent: 'p#S1', epic: 'p#E1' }))).toBe(false)
    expect(isMatrixUnit(makeItem({ kind: 'question' }))).toBe(false)
    expect(isMatrixUnit(makeItem({ kind: 'epic', archived: true }))).toBe(false)
  })
})

describe('the column of a unit', () => {
  it('reads the hours left, a bound included, the last column above every bound', () => {
    const column = (estimate: Estimate) => matrixColumn(makeItem({ estimate }), columns, false)
    expect(column(hours(20))).toBe(0)
    expect(column(hours(20.5))).toBe(1)
    expect(column(hours(300, 80))).toBe(2)
    expect(column(hours(261))).toBe(4)
  })

  it('reads the total hours when done work is shown, and nothing without estimate or columns', () => {
    expect(matrixColumn(makeItem({ estimate: hours(300, 80) }), columns, true)).toBe(4)
    expect(matrixColumn(makeItem({ estimate: null }), columns, false)).toBeNull()
    expect(matrixColumn(makeItem({ estimate: hours(1) }), undefined, false)).toBeNull()
  })
})

describe('a quick win', () => {
  it('is an open unit of high impact in one of the two smallest columns', () => {
    const epic = makeItem({ kind: 'epic', impact: 'high', estimate: hours(36) })
    expect(isQuickWin(epic, columns)).toBe(true)
    expect(isQuickWin({ ...epic, estimate: hours(41) }, columns)).toBe(false)
    expect(isQuickWin({ ...epic, impact: 'medium' }, columns)).toBe(false)
    expect(isQuickWin({ ...epic, category: 'done' }, columns)).toBe(false)
    expect(isQuickWin(makeItem({ kind: 'task', parent: 'p#S1', impact: 'high', estimate: hours(2) }), columns)).toBe(false)
  })
})
