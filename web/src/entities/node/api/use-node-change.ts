import { useMutation, useQueryClient } from '@tanstack/react-query'
import { changeNode, queryKeys } from '@/shared/api'
import { toast } from '@/shared/ui'

export function useNodeChange() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: changeNode,
    onSuccess: () => {
      for (const queryKey of [queryKeys.nodes, queryKeys.doctor, queryKeys.personas, queryKeys.roles, queryKeys.rights, queryKeys.dashboard, queryKeys.repo]) {
        void queryClient.invalidateQueries({ queryKey })
      }
    },
    onError: (error) => {
      toast.error(`Could not change the node: ${error.message}`)
    },
  })
}
