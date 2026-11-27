import type { Question, QuestionOption } from '@/shared/api'

export function optionOf(question: Pick<Question, 'options'>, id: string | null): QuestionOption | null {
  return id === null ? null : question.options.find((option) => option.id === id) ?? null
}

export function recommendedOption(question: Pick<Question, 'options' | 'recommended'>): QuestionOption | null {
  return optionOf(question, question.recommended)
}

// The label of the answer given: an option's label when it named one, else the free text itself.
export function answerLabel(question: Pick<Question, 'options' | 'answer'>): string | null {
  return question.answer === null ? null : optionOf(question, question.answer)?.label ?? question.answer
}
