import type { Question } from '@/shared/api'
import { daysSince, today } from './age'
import { isMine } from './mine'

// The open questions asked to `handle`, the ones blocking the most items first, the oldest first
// among ties: the dashboard's "Waiting for your answer" panel (ADR-0031, T155).
export function waitingForYou(questions: Question[], handle: string, on: string = today()): Question[] {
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
