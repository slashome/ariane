import { CircleHelp } from 'lucide-react'
import { daysBetween, ItemLink, today } from '@/entities/item'
import { useOwner, useQuestions, waitingForYou } from '@/entities/question'
import { Badge } from '@/shared/ui'

export function WaitingForYouPanel() {
  const { data: questions = [] } = useQuestions()
  const owner = useOwner()
  const waiting = waitingForYou(questions, owner)

  if (owner === null && questions.some((question) => question.status === 'open')) {
    return (
      <section aria-labelledby="waiting-for-you" className="rounded-lg border border-violet-500/40 bg-violet-500/5 p-4 text-sm">
        <h2 id="waiting-for-you" className="mb-1 flex items-center gap-2 font-semibold">
          <CircleHelp className="size-4" aria-hidden />
          Waiting for your answer
        </h2>
        <p className="text-muted-foreground">
          Declare who you are to see the questions asked to you: <code>ariane config set owner &lt;handle&gt;</code>.
        </p>
      </section>
    )
  }

  if (waiting.length === 0) {
    return null
  }

  return (
    <section aria-labelledby="waiting-for-you" className="rounded-lg border border-violet-500/40 bg-violet-500/5 p-4">
      <h2 id="waiting-for-you" className="mb-2 flex items-center gap-2 text-sm font-semibold">
        <CircleHelp className="size-4" aria-hidden />
        Waiting for your answer
        <span className="font-normal text-muted-foreground">({waiting.length})</span>
      </h2>
      <ul className="space-y-1.5">
        {waiting.map((question) => {
          const age = daysBetween(question.created, today())
          const asQuestion = { kind: 'question' as const, node: question.node, id: question.id }
          return (
            <li key={question.path} className="flex items-center gap-2 text-sm">
              <ItemLink item={asQuestion} className="min-w-0 flex-1 truncate">
                {question.title ?? question.path}
              </ItemLink>
              {question.blocks.length > 0 && (
                <Badge className="bg-red-500/15 text-red-700 dark:text-red-300">
                  blocks {question.blocks.length}
                </Badge>
              )}
              {age !== null && <span className="shrink-0 text-xs text-muted-foreground">{age === 0 ? 'today' : `${age} d`}</span>}
            </li>
          )
        })}
      </ul>
    </section>
  )
}
