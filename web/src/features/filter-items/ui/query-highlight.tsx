import { useMemo, type ReactNode } from 'react'
import { HighlightTerms } from '@/shared/ui'
import { highlightTerms, parseQuery } from '../model/query'
import { useItemFilters } from '../model/use-item-filters'

export function QueryHighlight({ children }: { children: ReactNode }) {
  const { filters } = useItemFilters()
  const terms = useMemo(() => highlightTerms(parseQuery(filters.query)), [filters.query])
  return <HighlightTerms terms={terms}>{children}</HighlightTerms>
}
