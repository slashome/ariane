export function daysSince(since: string | null, on: string): number | null {
  if (since === null) {
    return null
  }
  const start = Date.parse(`${since}T00:00:00Z`)
  const end = Date.parse(`${on}T00:00:00Z`)
  return Number.isNaN(start) || Number.isNaN(end) ? null : Math.max(0, Math.round((end - start) / 86_400_000))
}

export function today(now: Date = new Date()): string {
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}
