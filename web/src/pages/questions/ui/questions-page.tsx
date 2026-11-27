import { CircleHelp } from 'lucide-react'
import { useMemo } from 'react'
import { indexByReference, useItems } from '@/entities/item'
import { useQuestions } from '@/entities/question'
import { inScope, useItemFilters } from '@/features/filter-items'
import type { Question } from '@/shared/api'
import { ownerHandle } from '@/shared/config'
import { useSearchParam } from '@/shared/lib'
import { EmptyState, ErrorState, LoadingState, PageHeader, Segmented, Switch } from '@/shared/ui'
import { filterQuestions, groupByNode, type StatusFilter } from '../model/questions'
import { QuestionRow } from './question-row'

const statuses: StatusFilter[] = ['open', 'answered', 'dropped']

export function QuestionsPage() {
  const { data: questions = [], isPending, error } = useQuestions()
  const { data: items = [] } = useItems()
  const { filters } = useItemFilters()
  const [status, setStatus] = useSearchParam('status')
  const [mine, setMine] = useSearchParam('mine')

  const scoped = useMemo(
    () => questions.filter((question) => inScope(question.node, filters.node, filters.includeDescendants)),
    [questions, filters.node, filters.includeDescendants],
  )
  const filtered = useMemo(
    () =>
      filterQuestions(scoped, {
        status: isStatus(status) ? status : null,
        mine: mine === '1',
        handle: ownerHandle,
      }),
    [scoped, status, mine],
  )
  const groups = useMemo(() => groupByNode(filtered), [filtered])
  const byReference = useMemo(() => indexByReference(items), [items])
  const open = scoped.filter((question) => question.status === 'open').length

  return (
    <div className="flex flex-col gap-4 p-6">
      <PageHeader
        title="Questions"
        description={isPending ? 'Loading…' : `${open} open, ${scoped.length} in scope`}
        actions={
          <>
            <Segmented label="Status" values={statuses} value={isStatus(status) ? status : null} onChange={setStatus} />
            <label className="flex items-center gap-2 text-sm text-muted-foreground">
              Mine
              <Switch checked={mine === '1'} onCheckedChange={(checked) => setMine(checked ? '1' : null)} aria-label="Only the questions asked to me" />
            </label>
          </>
        }
      />
      {error ? (
        <ErrorState message={`Could not load the questions: ${error.message}`} />
      ) : isPending ? (
        <LoadingState />
      ) : filtered.length === 0 ? (
        <EmptyState icon={CircleHelp} title={scoped.length === 0 ? 'No question here' : 'No question matches these filters'}>
          A question is a decision put to someone, created with <code>ariane ask</code> or an agent's questionnaire.
        </EmptyState>
      ) : (
        <div className="max-w-3xl space-y-6">
          {groups.map((group) => (
            <section key={group.key} aria-labelledby={`node-${group.key}`}>
              <h2 id={`node-${group.key}`} className="mb-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                {group.label} <span className="font-normal">({group.items.length})</span>
              </h2>
              <ul className="space-y-2">
                {group.items.map((question: Question) => (
                  <QuestionRow key={question.path} question={question} byReference={byReference} scope={filters.node ?? ''} />
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </div>
  )
}

function isStatus(value: string | null): value is StatusFilter {
  return value === 'open' || value === 'answered' || value === 'dropped'
}
