import type { Question } from '@/shared/api'
import { routes, searchParamKeys } from '@/shared/config'
import { isWithinNode } from '@/shared/lib'

export interface QuestionTally {
  waiting: number
  blocking: number
}

export function tallyQuestions(questions: Question[]): QuestionTally {
  return {
    waiting: questions.length,
    blocking: questions.filter((question) => question.blocks.length > 0).length,
  }
}

export function nodeTally(waiting: Question[], path: string): QuestionTally {
  return tallyQuestions(waiting.filter((question) => isWithinNode(question.node, path)))
}

export function countOutside(waiting: Question[], paths: string[]): number {
  return waiting.filter((question) => !paths.some((path) => isWithinNode(question.node, path))).length
}

export function waitingQuestionsLink(node: string | null): { pathname: string; search: string } {
  const params = new URLSearchParams()
  if (node !== null) {
    params.set(searchParamKeys.node, node)
    params.set(searchParamKeys.descendants, '1')
  }
  params.set(searchParamKeys.status, 'open')
  params.set(searchParamKeys.mine, '1')
  return { pathname: routes.questions, search: `?${params.toString()}` }
}
