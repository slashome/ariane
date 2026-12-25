import { useMutation, useQueryClient } from '@tanstack/react-query'
import { ApiError, queryKeys, unclaimItem, type Item } from '@/shared/api'
import { toast } from '@/shared/ui'

export interface ItemUnclaim {
  item: Pick<Item, 'path' | 'reference' | 'claimed_by'>
  holder: string
}

export function useUnclaimItem() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ item, holder }: ItemUnclaim) => unclaimItem({ path: item.path, from: holder }),
    onError: (error, { item }) => {
      if (error instanceof ApiError && error.status === 409) {
        toast.warning(`${item.reference ?? item.path}: the holder changed, reloaded`)
      } else {
        toast.error(`Could not unclaim: ${error.message}`)
      }
      void queryClient.invalidateQueries({ queryKey: queryKeys.items })
      void queryClient.invalidateQueries({ queryKey: queryKeys.itemDetails })
    },
    onSuccess: ({ held_by }, { item }) => {
      toast.success(`${item.reference ?? item.path} unclaimed (held by ${held_by}), committed and pushed`)
      void queryClient.invalidateQueries({ queryKey: queryKeys.items })
      void queryClient.invalidateQueries({ queryKey: queryKeys.itemDetails })
      void queryClient.invalidateQueries({ queryKey: queryKeys.repo })
      void queryClient.invalidateQueries({ queryKey: queryKeys.people })
    },
  })
}
