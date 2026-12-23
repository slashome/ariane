import { useQuery } from '@tanstack/react-query'
import { fetchFile, fetchListing, fetchRepositories, queryKeys } from '@/shared/api'

export function useRepositories(node: string) {
  return useQuery({ queryKey: queryKeys.repositories(node), queryFn: () => fetchRepositories(node) })
}

export function useListing(node: string, repository: string | null, path: string, enabled = true) {
  return useQuery({
    queryKey: queryKeys.listing(node, repository ?? '', path),
    queryFn: () => fetchListing(node, repository ?? '', path),
    enabled: enabled && repository !== null,
    retry: false,
  })
}

export function useFile(node: string, repository: string | null, path: string, enabled = true) {
  return useQuery({
    queryKey: queryKeys.file(node, repository ?? '', path),
    queryFn: () => fetchFile(node, repository ?? '', path),
    enabled: enabled && repository !== null && path !== '',
    retry: false,
  })
}
