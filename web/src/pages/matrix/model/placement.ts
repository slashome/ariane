import { enumValues, sizeValues } from '@/entities/schema'
import { isClosed, isWorkItem } from '@/entities/item'
import { hoursOfSize, isSize, type Item, type NodeSummary, type Pricing, type Schema, type Size } from '@/shared/api'

export interface Matrix {
  sizes: Size[]
  impacts: string[]
  cells: Map<string, Item[]>
  unestimated: Item[]
}

export function cellId(impact: string, size: number): string {
  return `cell:${impact}:${size}`
}

export function parseCellId(id: string): { impact: string; size: Size } | null {
  const [prefix, impact, raw] = id.split(':')
  const size = Number(raw)
  return prefix === 'cell' && impact && isSize(size) ? { impact, size } : null
}

export function isQuickWin(matrix: Pick<Matrix, 'sizes' | 'impacts'>, impact: string, size: Size): boolean {
  return matrix.sizes.slice(0, 2).includes(size) && matrix.impacts[0] === impact
}

export function sharedPricing(nodes: NodeSummary[], items: Item[]): Pricing | null {
  const paths = new Set(items.map((item) => item.node))
  const pricings = nodes.filter((node) => paths.has(node.path)).map((node) => node.estimates)
  const [first] = pricings
  if (!first || pricings.some((pricing) => !pricing || JSON.stringify(pricing) !== JSON.stringify(first))) {
    return null
  }
  return first
}

export function sizeHours(pricing: Pricing | null, size: Size): number | null {
  return pricing === null ? null : hoursOfSize(pricing, size)
}

export function placeItems(items: Item[], schema: Schema | undefined, includeClosed: boolean): Matrix {
  const sizes = sizeValues(schema)
  const impacts = [...enumValues(schema, 'impact')].reverse()
  const cells = new Map<string, Item[]>()
  const unestimated: Item[] = []
  for (const item of items) {
    if (item.archived || !isWorkItem(item) || (!includeClosed && isClosed(item.category))) {
      continue
    }
    if (isSize(item.size) && item.impact !== null && sizes.includes(item.size) && impacts.includes(item.impact)) {
      const id = cellId(item.impact, item.size)
      cells.set(id, [...(cells.get(id) ?? []), item])
    } else {
      unestimated.push(item)
    }
  }
  return { sizes, impacts, cells, unestimated }
}
