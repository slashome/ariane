import { daysBetween, indexByReference, ItemLink, today, useItems } from '@/entities/item'
import { peopleOf, useNodes } from '@/entities/node'
import { answerLabel } from '@/entities/question'
import type { Question } from '@/shared/api'
import { AnswerForm } from './answer-form'

// What a question's page shows besides its body: who must answer and since when, what it blocks,
// then the answer form while it is open, or the answer given and what it created (T156).
export function QuestionAnswer({ question }: { question: Question }) {
  const { data: nodes = [] } = useNodes()
  const { data: items = [] } = useItems()
  const people = peopleOf(nodes, question.node)
  const askedTo = question.asked_to.map((handle) => people[handle]?.name ?? handle).join(', ')
  const age = daysBetween(question.created, today())
  const byReference = indexByReference(items)
  const outcome = question.outcome
    .map((reference) => byReference.get(reference))
    .filter((item): item is NonNullable<typeof item> => item !== undefined)

  return (
    <section className="space-y-4">
      <p className="text-sm text-muted-foreground">
        Asked to {askedTo || '—'}
        {age !== null && <> · {age === 0 ? 'today' : `${age} d ago`}</>}
        {question.blocks.length > 0 && (
          <>
            {' '}
            · blocks {question.blocks.length} {question.blocks.length === 1 ? 'item' : 'items'}
          </>
        )}
      </p>
      {question.status === 'open' ? (
        <AnswerForm question={question} />
      ) : (
        <div className="space-y-3 rounded-lg border border-border p-4 text-sm">
          <p>
            <span className="font-semibold">{question.status === 'dropped' ? 'Dropped' : 'Answered'}</span>
            {question.status === 'answered' && <>: {answerLabel(question)}</>}
            {question.answered && <span className="text-muted-foreground"> on {question.answered}</span>}
          </p>
          {outcome.length > 0 && (
            <div>
              <h3 className="mb-1 text-xs font-semibold tracking-wide text-muted-foreground uppercase">Created</h3>
              <ul className="space-y-1">
                {outcome.map((item) => (
                  <li key={item.path}>
                    <span className="mr-2 font-mono text-xs text-muted-foreground">{item.id}</span>
                    <ItemLink item={item}>{item.title ?? item.path}</ItemLink>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </section>
  )
}
