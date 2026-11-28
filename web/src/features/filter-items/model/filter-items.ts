import type { Category, Item, Kind } from '@/shared/api'
import { isWithinNode } from '@/shared/lib'
import { matchesQuery } from './match'
import { parseQuery } from './query'
import type { RankOrders } from './vocabulary'

export interface ItemFilters {
  query: string
  orders: RankOrders
  node: string | null
  kinds: Kind[]
  categories: Category[]
  includeArchived: boolean
  includeDescendants: boolean
}

export const emptyFilters: ItemFilters = {
  query: '',
  orders: {},
  node: null,
  kinds: [],
  categories: [],
  includeArchived: false,
  includeDescendants: false,
}

export type Scope = Pick<ItemFilters, 'node' | 'includeArchived' | 'includeDescendants'>

export function inScope(path: string, node: string | null, includeDescendants: boolean): boolean {
  return node === null || (includeDescendants ? isWithinNode(path, node) : path === node)
}

export function scopeItems(items: Item[], scope: Scope, kinds: Kind[] = []): Item[] {
  return filterItems(items, {
    ...emptyFilters,
    node: scope.node,
    includeArchived: scope.includeArchived,
    includeDescendants: scope.includeDescendants,
    kinds,
  })
}

export function filterItems(items: Item[], filters: ItemFilters): Item[] {
  const query = parseQuery(filters.query)
  return items.filter(
    (item) =>
      (filters.includeArchived || !item.archived) &&
      inScope(item.node, filters.node, filters.includeDescendants) &&
      (filters.kinds.length === 0 || filters.kinds.includes(item.kind)) &&
      (filters.categories.length === 0 || (item.category !== null && filters.categories.includes(item.category))) &&
      matchesQuery(item, query, filters.orders),
  )
}
