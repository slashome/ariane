import { groupBy, type Group } from '@/entities/item'
import { isMine } from '@/entities/question'
import type { Question } from '@/shared/api'
import { displayNode } from '@/shared/lib'

export type StatusFilter = 'open' | 'answered' | 'dropped'

export interface QuestionFilters {
  status: StatusFilter | null
  mine: boolean
  handle: string | null
}

export function filterQuestions(questions: Question[], { status, mine, handle }: QuestionFilters): Question[] {
  return questions.filter((question) => (status === null || question.status === status) && (!mine || isMine(question, handle)))
}

export function groupByNode(questions: Question[]): Group<Question>[] {
  return groupBy(questions, (question) => question.node, 'Home', displayNode)
}
