import type { Pointer, PointerResolution } from '@/shared/api'
import type { FilesPlace } from '@/shared/config'

export function decodedHref(href: string): string {
  try {
    return decodeURIComponent(href)
  } catch {
    return href
  }
}

export function pointerFor(pointers: readonly Pointer[], href: string): Pointer | null {
  const target = decodedHref(href)
  return pointers.find((pointer) => pointer.target === target) ?? null
}

export function pointerPlace(node: string, pointer: Pointer): FilesPlace {
  const repository = pointer.resolution.state === 'found' ? pointer.resolution.repository : null
  return { node, repository, path: pointer.path }
}

export function isTrouble(resolution: PointerResolution): boolean {
  return resolution.state === 'missing' || resolution.state === 'ambiguous'
}

export function describeResolution(resolution: PointerResolution): string {
  switch (resolution.state) {
    case 'found':
      return resolution.missing_branch
        ? `${resolution.repository}, ${resolution.branch} (${resolution.missing_branch} not fetched)`
        : `${resolution.repository}, ${resolution.branch}`
    case 'missing':
      return `Missing from ${resolution.repositories.map((repository, index) => `${repository} (${resolution.branches[index] ?? '?'})`).join(', ')}`
    case 'ambiguous':
      return `In several repositories: ${resolution.repositories.join(', ')}`
    case 'unknown':
      return `Not checked: no clone of ${resolution.without_clone.join(', ')} on this machine`
    case 'no_repository':
      return 'Not checked: the node names no repository'
  }
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}
