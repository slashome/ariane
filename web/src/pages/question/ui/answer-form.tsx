import { useState, type FormEvent } from 'react'
import { useAnswerQuestion } from '@/entities/question'
import type { Question } from '@/shared/api'
import { cn } from '@/shared/lib'
import { Button } from '@/shared/ui'
import { givenFrom, parseTaskTitles, type AnswerDraft } from '../model/answer-form'

const otherChoice = '__other__'

// The options with their summary, the recommended one first and marked, "Other" to add a new one,
// a field for the reasoning and an optional "Tasks to create", one title per line (T156). Submitting
// runs the same code `ariane answer` does (ADR-0031).
export function AnswerForm({ question }: { question: Question }) {
  const answer = useAnswerQuestion()
  const hasOptions = question.options.length > 0
  const ordered = [...question.options].sort((left, right) =>
    left.id === question.recommended ? -1 : right.id === question.recommended ? 1 : 0,
  )
  const [choice, setChoice] = useState<string | null>(question.recommended)
  const [otherId, setOtherId] = useState('')
  const [otherLabel, setOtherLabel] = useState('')
  const [text, setText] = useState('')
  const [reason, setReason] = useState('')
  const [tasksText, setTasksText] = useState('')

  const addingOther = choice === otherChoice
  const draft: AnswerDraft = { hasOptions, choice: addingOther ? null : choice, addingOther, otherId, otherLabel, text }
  const given = givenFrom(draft)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (given === null) {
      return
    }
    answer.mutate({
      reference: question.reference ?? question.path,
      given,
      reason: reason.trim() === '' ? undefined : reason.trim(),
      tasks: parseTaskTitles(tasksText),
    })
  }

  return (
    <form onSubmit={submit} className="space-y-4 rounded-lg border border-border p-4">
      {hasOptions ? (
        <fieldset className="space-y-2">
          <legend className="text-sm font-semibold">Answer</legend>
          <ul className="space-y-1.5">
            {ordered.map((option) => (
              <li key={option.id}>
                <label
                  className={cn(
                    'flex cursor-pointer items-start gap-2 rounded-md border border-border p-2 text-sm',
                    choice === option.id && 'border-primary bg-primary/5',
                  )}
                >
                  <input
                    type="radio"
                    name="answer-option"
                    className="mt-0.5"
                    checked={choice === option.id}
                    onChange={() => setChoice(option.id)}
                  />
                  <span className="min-w-0 flex-1">
                    <span className="font-medium">{option.label}</span>
                    {option.id === question.recommended && (
                      <span className="ml-2 rounded-full bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary">Recommended</span>
                    )}
                    {option.summary && <span className="mt-0.5 block text-xs text-muted-foreground">{option.summary}</span>}
                  </span>
                </label>
              </li>
            ))}
            <li>
              <label
                className={cn(
                  'flex cursor-pointer items-start gap-2 rounded-md border border-border p-2 text-sm',
                  addingOther && 'border-primary bg-primary/5',
                )}
              >
                <input type="radio" name="answer-option" className="mt-0.5" checked={addingOther} onChange={() => setChoice(otherChoice)} />
                <span className="min-w-0 flex-1 space-y-1.5">
                  <span className="font-medium">Other</span>
                  {addingOther && (
                    <span className="flex flex-wrap gap-2">
                      <input
                        aria-label="New option id"
                        placeholder="id"
                        value={otherId}
                        onChange={(event) => setOtherId(event.target.value)}
                        className="h-8 w-28 rounded-md border border-border bg-background px-2 text-xs"
                      />
                      <input
                        aria-label="New option label"
                        placeholder="Label"
                        value={otherLabel}
                        onChange={(event) => setOtherLabel(event.target.value)}
                        className="h-8 flex-1 rounded-md border border-border bg-background px-2 text-xs"
                      />
                    </span>
                  )}
                </span>
              </label>
            </li>
          </ul>
        </fieldset>
      ) : (
        <label className="flex flex-col gap-1 text-sm">
          <span className="font-semibold">Answer</span>
          <textarea
            value={text}
            onChange={(event) => setText(event.target.value)}
            rows={3}
            className="w-full resize-y rounded-md border border-border bg-background p-2 text-sm"
          />
        </label>
      )}
      <label className="flex flex-col gap-1 text-sm">
        <span className="font-semibold">Reasoning</span>
        <textarea
          value={reason}
          onChange={(event) => setReason(event.target.value)}
          rows={3}
          placeholder="Why — goes into the ## Réponse section"
          className="w-full resize-y rounded-md border border-border bg-background p-2 text-sm"
        />
      </label>
      <label className="flex flex-col gap-1 text-sm">
        <span className="font-semibold">Tasks to create from this answer?</span>
        <textarea
          value={tasksText}
          onChange={(event) => setTasksText(event.target.value)}
          rows={3}
          placeholder="One title per line, optional"
          className="w-full resize-y rounded-md border border-border bg-background p-2 text-sm"
        />
      </label>
      <div className="flex justify-end">
        <Button type="submit" disabled={given === null || answer.isPending}>
          {answer.isPending ? 'Answering…' : 'Answer'}
        </Button>
      </div>
    </form>
  )
}
