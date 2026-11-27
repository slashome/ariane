import { CircleHelp } from 'lucide-react'
import { daysBetween, ItemLink, today } from '@/entities/item'
import { peopleOf, useNodes } from '@/entities/node'
import { answerLabel, QuestionStatusBadge, recommendedOption } from '@/entities/question'
import type { Item, Question } from '@/shared/api'
import { displayNode } from '@/shared/lib'
import { Badge } from '@/shared/ui'

function Askees({ asked_to, people }: { asked_to: string[]; people: Record<string, { name: string }> }) {
  return <span>{asked_to.map((handle) => people[handle]?.name ?? handle).join(', ')}</span>
}

export function QuestionRow({ question, byReference, scope }: { question: Question; byReference: Map<string, Item>; scope: string }) {
  const { data: nodes = [] } = useNodes()
  const people = peopleOf(nodes, question.node)
  const age = daysBetween(question.created, today())
  const parent = question.parent !== null ? byReference.get(question.parent) : undefined
  const recommended = recommendedOption(question)
  const asQuestion = { kind: 'question' as const, node: question.node, id: question.id }

  return (
    <li className="flex flex-col gap-1 rounded-md border border-border bg-background p-3 text-sm shadow-xs">
      <div className="flex flex-wrap items-center gap-2">
        <CircleHelp className="size-4 shrink-0 text-muted-foreground" aria-hidden />
        <h3 className="min-w-0 flex-1 font-medium">
          <ItemLink item={asQuestion}>{question.title ?? question.path}</ItemLink>
        </h3>
        <QuestionStatusBadge status={question.status} />
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
        {question.node !== scope && <span className="font-mono">{displayNode(question.node)}</span>}
        {parent && (
          <span>
            Part of <ItemLink item={parent}>{parent.title ?? parent.id}</ItemLink>
          </span>
        )}
        <span>
          Asked to <Askees asked_to={question.asked_to} people={people} />
        </span>
        {age !== null && <span>{age === 0 ? 'today' : `${age} d ago`}</span>}
        {question.blocks.length > 0 && (
          <Badge className="bg-red-500/15 text-red-700 dark:text-red-300">
            blocks {question.blocks.length} {question.blocks.length === 1 ? 'item' : 'items'}
          </Badge>
        )}
        {question.status === 'open' && recommended && <span>Recommends: {recommended.label}</span>}
        {question.status === 'answered' && <span>Answered: {answerLabel(question)}</span>}
      </div>
    </li>
  )
}
