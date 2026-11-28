import { useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { queryKeys, subscribeToChanges } from '@/shared/api'

const queryKeysUnaffectedByContentChanges: readonly unknown[] = [queryKeys.schema[0], queryKeys.proxy[0]]

export function LiveUpdates() {
  const queryClient = useQueryClient()
  useEffect(
    () =>
      subscribeToChanges(
        () =>
          void queryClient.invalidateQueries({
            predicate: (query) => !queryKeysUnaffectedByContentChanges.includes(query.queryKey[0]),
          }),
      ),
    [queryClient],
  )
  return null
}
