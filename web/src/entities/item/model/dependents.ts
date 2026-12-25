import { ApiError, type Dependent, type DropAnswer, type DropAnswers } from '@/shared/api'

function isDependent(value: unknown): value is Dependent {
  return typeof value === 'object' && value !== null && 'reference' in value && typeof value.reference === 'string'
}

export function dependentsOf(error: unknown): Dependent[] | null {
  if (!(error instanceof ApiError) || error.status !== 422) {
    return null
  }
  const body = error.body
  if (typeof body !== 'object' || body === null || !('dependents' in body) || !Array.isArray(body.dependents)) {
    return null
  }
  const dependents = body.dependents.filter(isDependent)
  return dependents.length > 0 ? dependents : null
}

export function withAnswers(given: DropAnswers, answers: Record<string, DropAnswer>): DropAnswers {
  return { ...given, each: { ...given.each, ...answers } }
}
