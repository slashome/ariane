import { ArrowUpRight, CircleHelp, Settings } from 'lucide-react'
import type { ReactNode } from 'react'
import { Link } from 'react-router'
import type { Category, Item } from '@/shared/api'
import { routes, searchParamKeys } from '@/shared/config'
import { cn, displayNode } from '@/shared/lib'
import { Markdown } from '@/shared/ui'
import type { CardStats } from '../model/card-stats'
import { waitingQuestionsLink, type QuestionTally } from '../model/waiting-questions'
import { CategoryBar, HolderChip } from '@/entities/item'

function QuestionsBadge({ path, tally }: { path: string; tally: QuestionTally }) {
  const blocking = tally.blocking > 0
  const label = `${tally.waiting} ${tally.waiting === 1 ? 'question' : 'questions'} waiting for you${blocking ? `, ${tally.blocking} blocking` : ''}`
  return (
    <Link
      to={waitingQuestionsLink(path)}
      aria-label={label}
      title={label}
      className={cn(
        'inline-flex shrink-0 items-center gap-1 rounded-full px-2 py-0.5 text-xs font-semibold whitespace-nowrap transition-colors',
        blocking
          ? 'bg-red-500/15 text-red-700 ring-1 ring-red-500/40 hover:bg-red-500/25 dark:text-red-300'
          : 'bg-violet-500/15 text-violet-700 ring-1 ring-violet-500/40 hover:bg-violet-500/25 dark:text-violet-300',
      )}
    >
      <CircleHelp className="size-3.5" aria-hidden />
      <span>{tally.waiting}</span>
      {blocking && <span>· {tally.blocking} blocking</span>}
    </Link>
  )
}

function Section({ title, items, empty }: { title: string; items: Item[]; empty: string }) {
  return (
    <div>
      <h3 className="mb-1 text-xs font-semibold tracking-wide text-muted-foreground uppercase">{title}</h3>
      {items.length === 0 ? (
        <p className="text-xs text-muted-foreground">{empty}</p>
      ) : (
        <ul className="space-y-0.5 text-sm">
          {items.map((item) => (
            <li key={item.path} className="flex gap-2">
              <span className="shrink-0 font-mono text-xs text-muted-foreground">{item.id ?? '—'}</span>
              <span className="min-w-0 truncate" title={item.title ?? item.path}>
                {item.title ?? item.path}
              </span>
              {item.claimed_by !== null && <HolderChip holder={item.claimed_by} people={{}} className="ml-auto shrink-0" />}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

export function NodeCard({
  path,
  description,
  stats,
  questions,
  labels,
  toolbar,
  className,
}: {
  path: string
  description?: string | null
  stats: CardStats
  questions?: QuestionTally | null
  labels: (category: Category) => string
  toolbar?: ReactNode
  className?: string
}) {
  return (
    <article className={cn('flex flex-col gap-3 rounded-lg border border-border bg-background p-4', className)}>
      <header className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex min-w-0 items-center gap-2">
            <Link
              to={{ pathname: '/tasks', search: `?node=${encodeURIComponent(path)}` }}
              className="inline-flex min-w-0 items-center gap-1 font-mono text-sm font-medium hover:underline"
            >
              <span className="truncate">{displayNode(path)}</span>
              <ArrowUpRight className="size-3.5 shrink-0" aria-hidden />
            </Link>
            {questions && questions.waiting > 0 && <QuestionsBadge path={path} tally={questions} />}
          </div>
          <p className="text-xs text-muted-foreground">
            {stats.total} live items
            {stats.held > 0 && <> · {stats.held} held</>}
            {stats.available > 0 && <> · {stats.available} available</>} · last movement {stats.lastChange ?? 'unknown'}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <Link
            to={{ pathname: routes.nodeSettings, search: `?${new URLSearchParams({ [searchParamKeys.node]: path }).toString()}` }}
            className="icon-button size-6"
            aria-label={`Settings of ${displayNode(path)}`}
            title={`Settings of ${displayNode(path)}`}
          >
            <Settings className="size-4" aria-hidden />
          </Link>
          {toolbar}
        </div>
      </header>
      {description && (
        <details className="text-sm">
          <summary className="cursor-pointer text-xs font-semibold tracking-wide text-muted-foreground uppercase">About</summary>
          <Markdown source={description} className="mt-1" />
        </details>
      )}
      <CategoryBar counts={stats.counts} labels={labels} />
      <div className="grid grid-cols-2 gap-3">
        <Section title="Quick wins" items={stats.quickWins} empty="None — an epic or work outside any epic, high impact, within two weeks of work" />
        <Section title="Blockers" items={stats.blockers} empty="Nothing blocked" />
      </div>
    </article>
  )
}
