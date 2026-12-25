import { Hourglass, Split } from 'lucide-react'
import type { HTMLAttributes, ReactNode } from 'react'
import type { Item, Person } from '@/shared/api'
import { cn, displayNode } from '@/shared/lib'
import { Highlight } from '@/shared/ui'
import { EstimateChip } from './estimate-chip'
import { HolderChip } from './holder-chip'

function Chip({ children }: { children: ReactNode }) {
  return <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">{children}</span>
}

export function ItemCard({
  item,
  showNode,
  aside,
  action,
  waiting,
  people = {},
  selected,
  className,
  ...props
}: {
  item: Item
  showNode?: boolean
  aside?: ReactNode
  action?: ReactNode
  waiting?: string
  people?: Record<string, Person>
  selected?: boolean
} & HTMLAttributes<HTMLDivElement>) {
  const concurrent = item.availability === 'concurrent' ? (item.concurrent_with ?? []) : []
  const chips = [
    item.impact && `impact ${item.impact}`,
    item.priority && `prio ${item.priority}`,
  ].filter((chip): chip is string => Boolean(chip))
  return (
    <div
      className={cn(
        'rounded-md border border-border bg-background p-2.5 text-sm shadow-xs',
        selected && 'border-accent ring-2 ring-accent/40',
        className,
      )}
      {...props}
    >
      <div className="flex items-start justify-between gap-2">
        <p className="line-clamp-3 min-w-0 leading-snug">
          <Highlight text={item.title ?? item.path} />
        </p>
        {aside}
      </div>
      {waiting && (
        <p className="mt-1.5 inline-flex items-center gap-1 rounded bg-violet-500/15 px-1.5 py-0.5 text-[11px] text-violet-700 dark:text-violet-300">
          <Hourglass className="size-3" aria-hidden />
          {waiting}
        </p>
      )}
      {(item.claimed_by !== null || concurrent.length > 0) && (
        <div className="mt-1.5 flex flex-wrap gap-1">
          {item.claimed_by !== null && <HolderChip holder={item.claimed_by} people={people} />}
          {concurrent.length > 0 && (
            <span
              title={`Concurrent with ${concurrent.map((entry) => `${entry.reference} (${entry.reason})`).join(', ')}`}
              className="inline-flex items-center gap-1 rounded bg-orange-500/15 px-1.5 py-0.5 text-[11px] text-orange-700 dark:text-orange-300"
            >
              <Split className="size-3" aria-hidden />
              Concurrent with {concurrent.map((entry) => entry.reference.slice(entry.reference.indexOf('#') + 1)).join(', ')}
            </span>
          )}
        </div>
      )}
      <div className="mt-2 flex flex-wrap items-center gap-1">
        <span className="font-mono text-[10px] text-muted-foreground">
          <Highlight text={item.id ?? '—'} />
        </span>
        {showNode && <span className="truncate font-mono text-[10px] text-muted-foreground">{displayNode(item.node)}</span>}
        <EstimateChip item={item} />
        {chips.map((chip) => (
          <Chip key={chip}>{chip}</Chip>
        ))}
        {item.external.map((link) => (
          <Chip key={link}>{link}</Chip>
        ))}
        {action && <span className="ml-auto">{action}</span>}
      </div>
    </div>
  )
}
