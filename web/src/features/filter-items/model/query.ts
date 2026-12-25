export const filterKeys = ['status', 'category', 'is', 'size', 'impact', 'priority', 'epic'] as const
export type FilterKey = (typeof filterKeys)[number]

export const rankedKeys = ['size', 'impact', 'priority'] as const
export type RankedKey = (typeof rankedKeys)[number]

export const isValues = ['open', 'closed', 'available', 'claimed'] as const

export type Comparator = '=' | '<' | '<=' | '>' | '>='

export interface InputSelectionSpan {
  start: number
  end: number
}

export type Clause = InputSelectionSpan & { negated: boolean } & (
    | { type: 'text'; text: string }
    | { type: 'filter'; key: FilterKey; comparator: Comparator; values: string[] }
    | { type: 'person'; handle: string }
    | { type: 'unknown'; key: string; text: string }
  )

export interface ItemQuery {
  clauses: Clause[]
}

export function isFilterKey(key: string): key is FilterKey {
  return (filterKeys as readonly string[]).includes(key)
}

export function isRankedKey(key: string): key is RankedKey {
  return (rankedKeys as readonly string[]).includes(key)
}

export function isSizeNumber(value: string): boolean {
  return /^\d+$/.test(value.trim())
}

export function tokenize(text: string): InputSelectionSpan[] {
  const spans: InputSelectionSpan[] = []
  let index = 0
  while (index < text.length) {
    if (/\s/.test(text.charAt(index))) {
      index += 1
      continue
    }
    const start = index
    const quote = text[index] === '"' || (text[index] === '-' && text[index + 1] === '"') ? text.indexOf('"', index) : -1
    if (quote !== -1) {
      const closing = text.indexOf('"', quote + 1)
      index = closing === -1 ? text.length : closing + 1
    } else {
      while (index < text.length && !/\s/.test(text.charAt(index))) {
        index += 1
      }
    }
    spans.push({ start, end: index })
  }
  return spans
}

const comparatorPattern = /^(<=|>=|<|>|=)?(.*)$/s

export function parseClause(raw: string, span: InputSelectionSpan): Clause {
  const negated = raw.length > 1 && raw.startsWith('-')
  const body = negated ? raw.slice(1) : raw
  if (body.startsWith('"')) {
    return { ...span, negated, type: 'text', text: body.slice(1, body.endsWith('"') && body.length > 1 ? -1 : undefined) }
  }
  if (body.startsWith('@')) {
    return { ...span, negated, type: 'person', handle: body.slice(1) }
  }
  const pair = /^([A-Za-z_]+):(.*)$/s.exec(body)
  if (pair === null) {
    return { ...span, negated, type: 'text', text: body }
  }
  const [, written = '', value = ''] = pair
  const key = written.toLowerCase()
  if (!isFilterKey(key)) {
    return { ...span, negated, type: 'unknown', key, text: body }
  }
  const [, comparator = '=', rest = ''] = comparatorPattern.exec(value) ?? []
  const values = rest.split(',').filter((value) => value !== '')
  return { ...span, negated, type: 'filter', key, comparator: comparator as Comparator, values }
}

export function parseQuery(text: string): ItemQuery {
  return { clauses: tokenize(text).map((span) => parseClause(text.slice(span.start, span.end), span)) }
}

export function formatClause(clause: Clause): string {
  const sign = clause.negated ? '-' : ''
  switch (clause.type) {
    case 'text':
      return `${sign}${/\s/.test(clause.text) || clause.text.startsWith('"') ? `"${clause.text}"` : clause.text}`
    case 'filter':
      return `${sign}${clause.key}:${clause.comparator === '=' ? '' : clause.comparator}${clause.values.join(',')}`
    case 'person':
      return `${sign}@${clause.handle}`
    case 'unknown':
      return `${sign}${clause.text}`
  }
}

export function formatQuery(query: ItemQuery): string {
  return query.clauses.map(formatClause).join(' ')
}

export function highlightTerms(query: ItemQuery): string[] {
  return query.clauses.flatMap((clause) =>
    clause.negated ? [] : clause.type === 'text' || clause.type === 'unknown' ? [clause.text] : [],
  )
}
