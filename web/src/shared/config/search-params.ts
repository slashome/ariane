export const searchParamKeys = {
  node: 'node',
  query: 'q',
  kinds: 'kind',
  categories: 'category',
  archived: 'archived',
  preview: 'preview',
} as const

export function scopeSearch(search: string): string {
  const current = new URLSearchParams(search)
  const kept = new URLSearchParams()
  for (const key of [searchParamKeys.node, searchParamKeys.archived, searchParamKeys.query]) {
    const value = current.get(key)
    if (value !== null) {
      kept.set(key, value)
    }
  }
  const text = kept.toString()
  return text === '' ? '' : `?${text}`
}
