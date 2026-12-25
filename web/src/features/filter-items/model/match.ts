import { isClosed } from '@/entities/item'
import type { Item } from '@/shared/api'
import { foldText } from '@/shared/lib'
import { isSizeNumber, type Clause, type Comparator, type ItemQuery } from './query'
import type { RankOrders } from './vocabulary'

function same(left: string | null, right: string): boolean {
  return left !== null && foldText(left) === foldText(right)
}

function haystack(item: Item): string {
  return [item.title, item.id, item.reference, item.node, item.path, item.body]
    .filter((field): field is string => typeof field === 'string')
    .map(foldText)
    .join('\n')
}

function compare(index: number, target: number, comparator: Comparator): boolean {
  switch (comparator) {
    case '=':
      return index === target
    case '<':
      return index < target
    case '<=':
      return index <= target
    case '>':
      return index > target
    case '>=':
      return index >= target
  }
}

function matchesEpicReference(reference: string | null, value: string): boolean {
  return reference !== null && (same(reference, value) || same(reference.slice(reference.indexOf('#') + 1), value))
}

function rankOf(order: string[], value: string | null): number {
  return value === null ? -1 : order.findIndex((entry) => same(entry, value))
}

function isItemClosed(item: Item): boolean {
  return item.archived || (item.category !== null && isClosed(item.category))
}

function isState(item: Item, value: string): boolean {
  if (same('closed', value)) {
    return isItemClosed(item)
  }
  if (same('open', value)) {
    return !isItemClosed(item)
  }
  if (same('available', value)) {
    return item.availability === 'available'
  }
  return same('claimed', value) && item.claimed_by !== null
}

function isStillBeingTyped(clause: Clause): boolean {
  return (
    (clause.type === 'filter' && clause.values.length === 0) ||
    (clause.type === 'person' && clause.handle === '') ||
    (clause.type === 'text' && clause.text === '')
  )
}

function holds(clause: Clause, item: Item, orders: RankOrders, text: () => string): boolean {
  switch (clause.type) {
    case 'text':
    case 'unknown':
      return text().includes(foldText(clause.text))
    case 'person':
      return item.waiting_for.some((handle) => same(handle, clause.handle)) || same(item.claimed_by, clause.handle)
    case 'filter': {
      switch (clause.key) {
        case 'status':
          return clause.values.some((value) => same(item.status, value))
        case 'category':
          return clause.values.some((value) => same(item.category, value))
        case 'epic':
          return clause.values.some((value) => matchesEpicReference(item.epic, value))
        case 'is':
          return clause.values.some((value) => isState(item, value))
        case 'size': {
          const size = item.size
          return size !== null && clause.values.some((value) => isSizeNumber(value) && compare(size, Number(value), clause.comparator))
        }
        case 'impact':
        case 'priority': {
          const order = orders[clause.key] ?? []
          const index = rankOf(order, item[clause.key])
          return (
            index !== -1 &&
            clause.values.some((value) => {
              const target = rankOf(order, value)
              return target !== -1 && compare(index, target, clause.comparator)
            })
          )
        }
      }
    }
  }
}

export function matchesQuery(item: Item, query: ItemQuery, orders: RankOrders): boolean {
  let folded: string | null = null
  const text = () => (folded ??= haystack(item))
  return query.clauses.every((clause) => isStillBeingTyped(clause) || holds(clause, item, orders, text) !== clause.negated)
}
