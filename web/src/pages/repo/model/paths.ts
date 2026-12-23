import type { HostRepository } from '@/shared/api'

export function ancestorsOf(path: string): string[] {
  const segments = path.split('/').filter((segment) => segment !== '')
  return segments.map((_, index) => segments.slice(0, index + 1).join('/'))
}

export function parentOf(path: string): string {
  const cut = path.lastIndexOf('/')
  return cut < 0 ? '' : path.slice(0, cut)
}

export function nameOf(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1)
}

export function isMarkdown(path: string): boolean {
  return /\.(md|markdown|mdx)$/i.test(path)
}

export function chooseRepository(repositories: readonly HostRepository[], wanted: string | null): HostRepository | null {
  return (
    repositories.find((entry) => entry.repository === wanted) ??
    repositories.find((entry) => entry.cloned) ??
    repositories[0] ??
    null
  )
}

export function readmeOf(names: readonly string[]): string | null {
  return names.find((name) => /^readme(\.(md|markdown))?$/i.test(name)) ?? null
}

export function linkedPath(from: string, href: string): string | null {
  if (href === '' || href.startsWith('#') || href.startsWith('/') || /^[a-z][a-z0-9+.-]*:/i.test(href)) {
    return null
  }
  const parts = parentOf(from).split('/').filter((segment) => segment !== '')
  for (const segment of decodeURIComponent(href.split('#')[0] ?? '').split('/')) {
    if (segment === '' || segment === '.') {
      continue
    }
    if (segment === '..') {
      if (parts.length === 0) {
        return null
      }
      parts.pop()
    } else {
      parts.push(segment)
    }
  }
  return parts.join('/')
}
