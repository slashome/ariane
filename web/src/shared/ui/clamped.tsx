import { useCallback, useId, useState, type ReactNode } from 'react'
import { cn } from '@/shared/lib'

export function Clamped({ children, className }: { children: ReactNode; className?: string }) {
  const [expanded, setExpanded] = useState(false)
  const [overflowing, setOverflowing] = useState(false)
  const contentId = useId()
  const measure = useCallback(
    (element: HTMLDivElement | null) => {
      if (element === null || expanded) {
        return undefined
      }
      const update = () => setOverflowing(element.scrollHeight > element.clientHeight + 1)
      update()
      if (typeof ResizeObserver === 'undefined') {
        return undefined
      }
      const observer = new ResizeObserver(update)
      observer.observe(element)
      return () => observer.disconnect()
    },
    [expanded],
  )
  return (
    <div className={className}>
      <div ref={measure} id={contentId} className={cn(!expanded && 'line-clamp-3')}>
        {children}
      </div>
      {(overflowing || expanded) && (
        <button
          type="button"
          aria-expanded={expanded}
          aria-controls={contentId}
          className="mt-0.5 text-xs font-medium text-primary underline-offset-2 hover:underline focus-visible:underline focus-visible:outline-none"
          onClick={() => setExpanded((open) => !open)}
        >
          {expanded ? 'Show less' : 'Show more'}
        </button>
      )}
    </div>
  )
}
