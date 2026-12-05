import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import {
  addPersona,
  addRight,
  addRole,
  ApiError,
  changePersona,
  changeRight,
  changeRole,
  fetchPersonas,
  fetchRights,
  fetchRoles,
  queryKeys,
  removePersona,
  removeRight,
  removeRole,
  type PersonaChange,
  type RightChange,
  type RoleChange,
} from '@/shared/api'
import { toast } from '@/shared/ui'

export function usePersonas() {
  return useQuery({ queryKey: queryKeys.personas, queryFn: fetchPersonas })
}

export function useRoles() {
  return useQuery({ queryKey: queryKeys.roles, queryFn: fetchRoles })
}

export function useRights() {
  return useQuery({ queryKey: queryKeys.rights, queryFn: fetchRights })
}

function useChange<T, D>(key: readonly string[], send: (input: T) => Promise<D>, done: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: send,
    onSuccess: (directories) => {
      queryClient.setQueryData(key, directories)
      for (const queryKey of [queryKeys.personas, queryKeys.roles, queryKeys.rights, queryKeys.nodes, queryKeys.items, queryKeys.repo]) {
        if (queryKey !== key) {
          void queryClient.invalidateQueries({ queryKey })
        }
      }
      toast.success(done)
    },
    onError: (error) => {
      if (!(error instanceof ApiError && error.status === 409)) {
        toast.error(error.message)
      }
    },
  })
}

type Removal = { node: string; id: string }

export const useAddPersona = () => useChange(queryKeys.personas, (persona: PersonaChange) => addPersona(persona), 'Persona added')
export const useChangePersona = () => useChange(queryKeys.personas, (persona: PersonaChange) => changePersona(persona), 'Persona saved')
export const useRemovePersona = () => useChange(queryKeys.personas, (persona: Removal) => removePersona(persona), 'Persona removed')
export const useAddRole = () => useChange(queryKeys.roles, (role: RoleChange) => addRole(role), 'Role added')
export const useChangeRole = () => useChange(queryKeys.roles, (role: RoleChange) => changeRole(role), 'Role saved')
export const useRemoveRole = () => useChange(queryKeys.roles, (role: Removal) => removeRole(role), 'Role removed')
export const useAddRight = () => useChange(queryKeys.rights, (right: RightChange) => addRight(right), 'Right added')
export const useChangeRight = () => useChange(queryKeys.rights, (right: RightChange) => changeRight(right), 'Right saved')
export const useRemoveRight = () => useChange(queryKeys.rights, (right: Removal) => removeRight(right), 'Right removed')
