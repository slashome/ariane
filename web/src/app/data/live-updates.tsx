import { useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { subscribeToChanges } from '@/shared/api'
import { refetchedOn } from './refetched-on'

export function LiveUpdates() {
  const queryClient = useQueryClient()
  useEffect(
    () =>
      subscribeToChanges(
        (scope) =>
          void queryClient.invalidateQueries({
            predicate: (query) => refetchedOn(scope, query.queryKey),
          }),
      ),
    [queryClient],
  )
  return null
}
