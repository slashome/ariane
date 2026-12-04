import { createContext, useContext, useMemo, type ReactNode } from 'react'
import { highlightRanges, splitByRanges, type Range } from '@/shared/lib'

const TermsContext = createContext<readonly string[]>([])

export function HighlightTerms({ terms, children }: { terms: readonly string[]; children: ReactNode }) {
  return <TermsContext.Provider value={terms}>{children}</TermsContext.Provider>
}

export function useHighlightTerms(): readonly string[] {
  return useContext(TermsContext)
}

export function Highlight({ text, terms, ranges }: { text: string; terms?: readonly string[]; ranges?: readonly Range[] }) {
  const shared = useContext(TermsContext)
  const active = terms ?? shared
  const segments = useMemo(() => splitByRanges(text, ranges ?? highlightRanges(text, active)), [text, ranges, active])
  if (!segments.some((segment) => segment.match)) {
    return text
  }
  return segments.map((segment, index) =>
    segment.match ? (
      <mark key={index} className="rounded-xs bg-amber-200/80 text-inherit dark:bg-amber-400/30">
        {segment.text}
      </mark>
    ) : (
      segment.text
    ),
  )
}
