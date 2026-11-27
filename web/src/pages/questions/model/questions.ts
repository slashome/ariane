import { groupBy, type Group } from '@/entities/item'
import { isMine } from '@/entities/question'
import type { Question } from '@/shared/api'
import { displayNode } from '@/shared/lib'

export type StatusFilter = 'open' | 'answered' | 'dropped'

export interface QuestionFilters {
  status: StatusFilter | null
  mine: boolean
  handle: string
}

// The questions in scope: by status when asked, and to `handle` only when `mine` is set (T154).
export function filterQuestions(questions: Question[], { status, mine, handle }: QuestionFilters): Question[] {
  return questions.filter((question) => (status === null || question.status === status) && (!mine || isMine(question, handle)))
}

// The questions grouped by node, each group in the order `/api/questions` already gives them:
// open first, then answered, then dropped, by id within (T154).
export function groupByNode(questions: Question[]): Group<Question>[] {
  return groupBy(questions, (question) => question.node, 'Home', displayNode)
}
