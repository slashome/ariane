import type { Item, MatrixColumns } from '@/shared/api'
import { isClosed } from './categories'

export const highImpact = 'high'

export function isMatrixUnit(item: Item): boolean {
  if (item.archived) {
    return false
  }
  switch (item.kind) {
    case 'epic':
      return true
    case 'story':
      return item.epic === null
    case 'task':
      return item.parent === null
    default:
      return false
  }
}

export function matrixHours(item: Item, includeClosed: boolean): number | null {
  if (item.estimate === null) {
    return null
  }
  return includeClosed ? item.estimate.hours : item.estimate.remaining_hours
}

export function matrixColumn(item: Item, columns: MatrixColumns | undefined, includeClosed: boolean): number | null {
  const hours = matrixHours(item, includeClosed)
  if (hours === null || columns === undefined || columns.columns.length === 0) {
    return null
  }
  const index = columns.columns.findIndex((column) => column.hours !== null && hours <= column.hours)
  return index === -1 ? columns.columns.length - 1 : index
}

export function isQuickWinCell(impact: string | null, column: number, quickWinColumns: number): boolean {
  return impact === highImpact && column < quickWinColumns
}

export function isQuickWin(item: Item, columns: MatrixColumns | undefined): boolean {
  if (!isMatrixUnit(item) || isClosed(item.category)) {
    return false
  }
  const column = matrixColumn(item, columns, false)
  return column !== null && columns !== undefined && isQuickWinCell(item.impact, column, columns.quick_win_columns)
}
