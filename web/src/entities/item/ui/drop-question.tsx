import { useState, type ReactNode } from 'react'
import type { Dependent, DropAnswer, DropAnswers } from '@/shared/api'
import { cn } from '@/shared/lib'
import { Button, Dialog } from '@/shared/ui'
import { dependentsOf, withAnswers } from '../model/dependents'

type Send = (answers: DropAnswers | undefined) => Promise<unknown>

interface Asking {
  dependents: Dependent[]
  given: DropAnswers
  send: Send
}

export interface DropQuestion {
  run: (send: Send) => void
  dialog: ReactNode
}

const choices: { value: DropAnswer; label: string; hint: string }[] = [
  { value: 'remove', label: 'Remove the dependency', hint: 'it no longer waits for the dropped item' },
  { value: 'drop', label: 'Drop it too', hint: 'its own dependents are asked next' },
  { value: 'keep', label: 'Keep it waiting', hint: 'the dependency stays, never met' },
]

function Choice({ name, value, chosen, onChoose }: { name: string; value: DropAnswer; chosen: boolean; onChoose: () => void }) {
  const choice = choices.find((entry) => entry.value === value)
  return (
    <label
      title={choice?.hint}
      className={cn(
        'flex cursor-pointer items-center rounded-full border border-border px-2.5 py-0.5 text-xs',
        chosen && 'border-primary bg-primary/10',
      )}
    >
      <input type="radio" name={name} className="sr-only" checked={chosen} onChange={onChoose} />
      {choice?.label}
    </label>
  )
}

function DependentRow({
  dependent,
  answer,
  onAnswer,
}: {
  dependent: Dependent
  answer: DropAnswer | undefined
  onAnswer: (answer: DropAnswer) => void
}) {
  return (
    <li className="space-y-1.5 rounded-md border border-border p-2.5">
      <p className="text-sm">
        <span className="mr-1.5 font-mono text-xs text-muted-foreground">{dependent.reference}</span>
        {dependent.title ?? dependent.reference}
        {dependent.status && <span className="ml-1.5 text-xs text-muted-foreground">({dependent.status})</span>}
      </p>
      <p className="text-xs text-muted-foreground">
        Depends on {dependent.depends_on}
        {dependent.inherited_by.length > 0 && <>, and so does the work under it: {dependent.inherited_by.join(', ')}</>}
      </p>
      <div role="radiogroup" aria-label={`What becomes of ${dependent.reference}`} className="flex flex-wrap gap-1.5">
        {choices.map((choice) => (
          <Choice
            key={choice.value}
            name={dependent.reference}
            value={choice.value}
            chosen={answer === choice.value}
            onChoose={() => onAnswer(choice.value)}
          />
        ))}
      </div>
    </li>
  )
}

function DropDialog({ asking, onAnswer, onCancel }: { asking: Asking | null; onAnswer: (answers: Record<string, DropAnswer>) => void; onCancel: () => void }) {
  const [answers, setAnswers] = useState<Record<string, DropAnswer>>({})
  const dependents = asking?.dependents ?? []
  const complete = dependents.length > 0 && dependents.every((dependent) => answers[dependent.reference] !== undefined)
  const answerAll = (answer: DropAnswer) =>
    setAnswers(Object.fromEntries(dependents.map((dependent) => [dependent.reference, answer])))
  const allAnswered = (answer: DropAnswer) => dependents.every((dependent) => answers[dependent.reference] === answer)
  const dropped = [...new Set(dependents.map((dependent) => dependent.depends_on))].join(', ')
  return (
    <Dialog
      open={asking !== null}
      onOpenChange={(open) => !open && onCancel()}
      title={dependents.length === 1 ? 'Drop it with a dependent?' : `Drop it with ${dependents.length} dependents?`}
      description={`Other items depend on ${dropped}. Say what becomes of each: nothing is written before every one has an answer.`}
      className="w-[36rem]"
    >
      <form
        className="flex min-h-0 flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault()
          if (complete) {
            onAnswer(answers)
          }
        }}
      >
        {dependents.length > 1 && (
          <div role="radiogroup" aria-label="Apply to all" className="flex flex-wrap items-center gap-1.5 text-xs">
            <span className="mr-1 text-muted-foreground">Apply to all</span>
            {choices.map((choice) => (
              <Choice key={choice.value} name="all" value={choice.value} chosen={allAnswered(choice.value)} onChoose={() => answerAll(choice.value)} />
            ))}
          </div>
        )}
        <ul className="min-h-0 space-y-2 overflow-y-auto">
          {dependents.map((dependent) => (
            <DependentRow
              key={dependent.reference}
              dependent={dependent}
              answer={answers[dependent.reference]}
              onAnswer={(answer) => setAnswers((current) => ({ ...current, [dependent.reference]: answer }))}
            />
          ))}
        </ul>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
          <Button type="submit" variant="destructive" disabled={!complete}>
            Drop
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

export function useDropQuestion(): DropQuestion {
  const [asking, setAsking] = useState<Asking | null>(null)
  const attempt = (send: Send, given: DropAnswers | undefined) => {
    send(given).catch((error: unknown) => {
      const dependents = dependentsOf(error)
      if (dependents !== null) {
        setAsking({ dependents, given: given ?? {}, send })
      }
    })
  }
  const run = (send: Send) => attempt(send, undefined)
  const dialog = (
    <DropDialog
      key={asking?.dependents.map((dependent) => dependent.reference).join(' ') ?? 'none'}
      asking={asking}
      onCancel={() => setAsking(null)}
      onAnswer={(answers) => {
        if (asking === null) {
          return
        }
        setAsking(null)
        attempt(asking.send, withAnswers(asking.given, answers))
      }}
    />
  )
  return { run, dialog }
}
