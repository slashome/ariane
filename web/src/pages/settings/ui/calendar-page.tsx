import { Lock } from 'lucide-react'
import { useItemFilters } from '@/features/filter-items'
import { displayNode } from '@/shared/lib'
import { PageHeader } from '@/shared/ui'
import { useCalendar } from '../api/use-calendar'
import { CalendarSection } from './calendar-section'

export function CalendarSettingsPage() {
  const { filters } = useItemFilters()
  const node = filters.node
  const { data: overview } = useCalendar()
  return (
    <div className="flex flex-col gap-6 p-6">
      <PageHeader
        title="Calendar"
        description={
          node === null
            ? 'Your work calendar: when you work on each node, and what takes time out of it'
            : `Your work calendar, from the point of view of ${displayNode(node)}`
        }
      />
      <section aria-labelledby="personal" className="space-y-4 rounded-lg border border-border p-4">
        <header className="space-y-1">
          <h2 id="personal" className="flex flex-wrap items-center gap-2 text-base font-semibold">
            <Lock className="size-4" aria-hidden />
            Personal
            <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs font-normal" data-testid="personal-file">
              {overview?.file ?? 'calendar.toml'}
            </code>
          </h2>
          <p className="text-xs text-muted-foreground">
            Your work calendar, in your personal repository: it turns hours into dates and is never shared with the team.
          </p>
        </header>
        <CalendarSection node={node} />
      </section>
    </div>
  )
}
