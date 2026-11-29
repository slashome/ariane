import { useQuery } from '@tanstack/react-query'
import { fetchMe, queryKeys } from '@/shared/api'

export function useOwner(): string | null {
  const { data } = useQuery({ queryKey: queryKeys.me, queryFn: fetchMe })
  return data?.owner ?? null
}
