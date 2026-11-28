import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { fetchSearch, queryKeys } from '@/shared/api'

export function useSearch(text: string, archived: boolean) {
  const q = text.trim()
  return useQuery({
    queryKey: queryKeys.search(q, archived),
    queryFn: () => fetchSearch(q, archived),
    enabled: q.length >= 2,
    placeholderData: keepPreviousData,
  })
}
