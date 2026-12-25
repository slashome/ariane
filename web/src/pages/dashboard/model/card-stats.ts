import { categoryOrder, isQuickWin, sortByManualOrder } from '@/entities/item'
import { findNode } from '@/entities/node'
import type { Category, Item, NodeSummary } from '@/shared/api'
import { isWithinNode } from '@/shared/lib'

export interface CardStats {
  counts: Record<Category, number>
  total: number
  quickWins: Item[]
  blockers: Item[]
  held: number
  available: number
  lastChange: string | null
}

const inManualOrder = (items: Item[]) => sortByManualOrder(items, (item) => item)

export function cardStats(items: Item[], nodes: NodeSummary[], path: string): CardStats {
  const live = items.filter((item) => !item.archived && isWithinNode(item.node, path))
  const counts = Object.fromEntries(categoryOrder.map((category) => [category, 0])) as Record<Category, number>
  for (const item of live) {
    if (item.category !== null) {
      counts[item.category] += 1
    }
  }
  const quickWins = inManualOrder(live.filter((item) => isQuickWin(item, findNode(nodes, item.node)?.matrix))).slice(0, 3)
  const blockers = inManualOrder(live.filter((item) => item.category === 'blocked')).slice(0, 3)
  const lastChange =
    nodes
      .filter((node) => isWithinNode(node.path, path))
      .map((node) => node.last_change ?? null)
      .filter((date): date is string => date !== null)
      .sort()
      .at(-1) ?? null
  return {
    counts,
    total: Object.values(counts).reduce((sum, count) => sum + count, 0),
    quickWins,
    blockers,
    held: live.filter((item) => item.claimed_by !== null).length,
    available: live.filter((item) => item.availability === 'available').length,
    lastChange,
  }
}
