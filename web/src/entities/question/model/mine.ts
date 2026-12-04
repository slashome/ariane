import type { Question } from '@/shared/api'

export function isMine(question: Pick<Question, 'asked_to'>, handle: string | null): boolean {
  return handle !== null && question.asked_to.includes(handle)
}
