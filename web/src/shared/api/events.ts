export type ChangeScope = 'tree' | 'proxy' | 'all'

export function changeScope(data: unknown): ChangeScope {
  try {
    const scope: unknown = typeof data === 'string' ? (JSON.parse(data) as { scope?: unknown }).scope : undefined
    return scope === 'tree' || scope === 'proxy' ? scope : 'all'
  } catch {
    return 'all'
  }
}

export function subscribeToChanges(onChange: (scope: ChangeScope) => void): () => void {
  if (typeof EventSource === 'undefined') {
    return () => undefined
  }
  const source = new EventSource('/api/events')
  const listener = (event: MessageEvent) => onChange(changeScope(event.data))
  source.addEventListener('changed', listener)
  return () => {
    source.removeEventListener('changed', listener)
    source.close()
  }
}
