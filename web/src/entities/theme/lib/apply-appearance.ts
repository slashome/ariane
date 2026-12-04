export function applyAppearance(resolved: 'light' | 'dark', document: Document = window.document) {
  const root = document.documentElement
  root.dataset.appearance = resolved
  root.style.colorScheme = resolved
}

export const systemDark = {
  matches: () => window.matchMedia('(prefers-color-scheme: dark)').matches,
  subscribe(listener: () => void) {
    const query = window.matchMedia('(prefers-color-scheme: dark)')
    query.addEventListener('change', listener)
    return () => query.removeEventListener('change', listener)
  },
}
