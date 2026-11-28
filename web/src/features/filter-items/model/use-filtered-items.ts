import { useMemo } from 'react'
import { enumValues, useSchema } from '@/entities/schema'
import type { Category, Item, Kind } from '@/shared/api'
import { filterItems } from './filter-items'
import { useItemFilters } from './use-item-filters'

export function useFilteredItems(items: Item[], view: { kinds?: Kind[]; categories?: Category[]; anyNode?: boolean } = {}) {
  const { filters } = useItemFilters()
  const { data: schema } = useSchema()
  const kinds = view.kinds?.join(',') ?? ''
  const categories = view.categories?.join(',') ?? ''
  const anyNode = view.anyNode ?? false
  return useMemo(() => {
    const scoped = {
      ...filters,
      node: anyNode ? null : filters.node,
      orders: { size: enumValues(schema, 'size'), impact: enumValues(schema, 'impact'), priority: enumValues(schema, 'priority') },
      kinds: kinds === '' ? [] : (kinds.split(',') as Kind[]),
      categories: categories === '' ? [] : (categories.split(',') as Category[]),
    }
    return { items: filterItems(items, scoped), total: filterItems(items, { ...scoped, query: '' }).length }
  }, [items, filters, schema, kinds, categories, anyNode])
}
