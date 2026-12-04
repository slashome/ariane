import { isClosed, isMatrixUnit, isQuickWinCell, matrixColumn } from '@/entities/item'
import { findNode } from '@/entities/node'
import { enumValues } from '@/entities/schema'
import type { Item, MatrixColumn, MatrixColumns, NodeSummary, Schema } from '@/shared/api'

export interface Matrix {
  columns: MatrixColumn[]
  shared: MatrixColumns | null
  quickWinColumns: number
  impacts: string[]
  cells: Map<string, Item[]>
  unestimated: Item[]
}

export function cellId(impact: string, column: number): string {
  return `cell:${impact}:${column}`
}

export function parseCellId(id: string): { impact: string; column: number } | null {
  const [prefix, impact, raw] = id.split(':')
  const column = Number(raw)
  return prefix === 'cell' && impact && raw !== '' && Number.isInteger(column) ? { impact, column } : null
}

export function columnsOf(nodes: NodeSummary[], path: string): MatrixColumns | undefined {
  return findNode(nodes, path)?.matrix
}

export function sharedColumns(nodes: NodeSummary[], items: Item[]): MatrixColumns | null {
  const paths = new Set(items.map((item) => item.node))
  const all = nodes.filter((node) => paths.has(node.path)).map((node) => node.matrix)
  const [first] = all
  if (!first || all.some((columns) => !columns || JSON.stringify(columns.columns) !== JSON.stringify(first.columns))) {
    return null
  }
  return first
}

export function isQuickWin(matrix: Pick<Matrix, 'impacts' | 'quickWinColumns'>, impact: string, column: number): boolean {
  return matrix.impacts[0] === impact && isQuickWinCell(impact, column, matrix.quickWinColumns)
}

function headerColumns(nodes: NodeSummary[], shared: MatrixColumns | null): MatrixColumn[] {
  if (shared) {
    return shared.columns
  }
  const any = nodes.find((node) => node.matrix)?.matrix
  return (any?.columns ?? []).map((column) => ({ ...column, hours: null }))
}

export function placeItems(items: Item[], nodes: NodeSummary[], schema: Schema | undefined, includeClosed: boolean): Matrix {
  const impacts = [...enumValues(schema, 'impact')].reverse()
  const units = items.filter((item) => isMatrixUnit(item) && (includeClosed || !isClosed(item.category)))
  const shared = sharedColumns(nodes, units)
  const cells = new Map<string, Item[]>()
  const unestimated: Item[] = []
  for (const item of units) {
    const column = matrixColumn(item, columnsOf(nodes, item.node), includeClosed)
    if (column === null) {
      continue
    }
    if (item.impact !== null && impacts.includes(item.impact)) {
      const id = cellId(item.impact, column)
      cells.set(id, [...(cells.get(id) ?? []), item])
    } else {
      unestimated.push(item)
    }
  }
  const quickWinColumns = nodes.find((node) => node.matrix)?.matrix?.quick_win_columns ?? 0
  return { columns: headerColumns(nodes, shared), shared, quickWinColumns, impacts, cells, unestimated }
}
