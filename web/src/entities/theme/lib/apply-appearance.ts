import type { ResolvedAppearance } from '../model/appearance'

export function colorSchemeOf(resolved: ResolvedAppearance): 'light' | 'dark' {
  return resolved === 'light' ? 'light' : 'dark'
}

export function applyAppearance(resolved: ResolvedAppearance, document: Document = window.document) {
  const root = document.documentElement
  root.dataset.appearance = resolved
  root.style.colorScheme = colorSchemeOf(resolved)
}

export const systemDark = {
  matches: () => window.matchMedia('(prefers-color-scheme: dark)').matches,
  subscribe(listener: () => void) {
    const query = window.matchMedia('(prefers-color-scheme: dark)')
    query.addEventListener('change', listener)
    return () => query.removeEventListener('change', listener)
  },
}
