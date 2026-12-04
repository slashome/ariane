import { compareNatural } from '@/entities/item'
import type { Item } from '@/shared/api'

export type TriageField = 'priority' | 'impact' | 'size'

export const triageFields: TriageField[] = ['priority', 'impact', 'size']

export type TriageValue = string | number

export function level(values: readonly TriageValue[], value: TriageValue | null): number {
  return value === null ? -1 : values.indexOf(value)
}

export function missingFields(item: Item): TriageField[] {
  return triageFields.filter((field) => item[field] === null)
}

export function triageOrder(items: Item[], levels: string[]): Item[] {
  const priority = (item: Item) => level(levels, item.priority)
  const impact = (item: Item) => level(levels, item.impact)
  const size = (item: Item) => item.size ?? Number.POSITIVE_INFINITY
  const byId = (left: Item, right: Item) => compareNatural(left.reference ?? left.path, right.reference ?? right.path)
  return [...items].sort(
    (left, right) =>
      priority(right) - priority(left) || impact(right) - impact(left) || compareSizes(size(left), size(right)) || byId(left, right),
  )
}

function compareSizes(left: number, right: number): number {
  return left === right ? 0 : left < right ? -1 : 1
}

export function cycle<T extends TriageValue>(values: readonly T[], current: T | null): T | null {
  if (current === null) {
    return values[0] ?? null
  }
  const index = values.indexOf(current)
  return index < 0 || index === values.length - 1 ? null : (values[index + 1] ?? null)
}
