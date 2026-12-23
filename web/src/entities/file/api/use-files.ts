import { useQuery } from '@tanstack/react-query'
import { fetchFile, fetchListing, fetchRepositories, queryKeys } from '@/shared/api'

export function useRepositories(node: string) {
  return useQuery({ queryKey: queryKeys.repositories(node), queryFn: () => fetchRepositories(node) })
}

export function useListing(repository: string | null, path: string, enabled = true) {
  return useQuery({
    queryKey: queryKeys.listing(repository ?? '', path),
    queryFn: () => fetchListing(repository ?? '', path),
    enabled: enabled && repository !== null,
    retry: false,
  })
}

export function useFile(repository: string | null, path: string, enabled = true) {
  return useQuery({
    queryKey: queryKeys.file(repository ?? '', path),
    queryFn: () => fetchFile(repository ?? '', path),
    enabled: enabled && repository !== null && path !== '',
    retry: false,
  })
}
