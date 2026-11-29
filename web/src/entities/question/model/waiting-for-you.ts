import type { Question } from '@/shared/api'
import { daysSince, today } from './age'
import { isMine } from './mine'

export function waitingForYou(questions: Question[], handle: string | null, on: string = today()): Question[] {
  return questions
    .filter((question) => question.status === 'open' && isMine(question, handle))
    .sort((left, right) => {
      const byBlocks = right.blocks.length - left.blocks.length
      if (byBlocks !== 0) {
        return byBlocks
      }
      return (daysSince(right.created, on) ?? 0) - (daysSince(left.created, on) ?? 0)
    })
}
