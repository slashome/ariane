import type { Question } from '@/shared/api'

export function isMine(question: Pick<Question, 'asked_to'>, handle: string): boolean {
  return question.asked_to.includes(handle)
}
