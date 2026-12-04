import { scopeItems } from '@/features/filter-items'
import type { Item } from '@/shared/api'

export function nodeCounts(
  items: Item[],
  paths: string[],
  toggles: { includeArchived: boolean; includeDescendants: boolean },
): Map<string, number> {
  return new Map(paths.map((path) => [path, scopeItems(items, { node: path, ...toggles }).length]))
}
