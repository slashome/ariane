import type { Category, Item } from '@/shared/api'

const categoriesKeepingAClaim: Category[] = ['in_progress', 'waiting', 'blocked']

export function endsClaim(category: Category | null): boolean {
  return category !== null && !categoriesKeepingAClaim.includes(category)
}

export function statusOptimism(item: Item, status: string, category: Category | null): Partial<Item> {
  return {
    status,
    category,
    ...(item.category === 'waiting' && category !== 'waiting' ? { waiting_for: [], waiting_on: null, waiting_since: null } : {}),
    ...(item.claimed_by !== null && endsClaim(category) ? { claimed_by: null } : {}),
  }
}
