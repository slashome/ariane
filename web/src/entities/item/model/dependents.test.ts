import { ApiError } from '@/shared/api'
import { dependentsOf, withAnswers } from './dependents'

const dependent = { reference: 'p#T2', title: 'B', status: 'todo', depends_on: 'p#T1', inherited_by: [] }

describe('dependentsOf', () => {
  it('reads the dependents of a refused drop', () => {
    const error = new ApiError('/api/items', 422, { error: 'dropping it leaves dependents without an answer', dependents: [dependent] })
    expect(dependentsOf(error)).toEqual([dependent])
  })

  it('reads nothing from any other failure', () => {
    expect(dependentsOf(new ApiError('/api/items', 422, { error: 'not in the workflow' }))).toBeNull()
    expect(dependentsOf(new ApiError('/api/items', 409, { dependents: [dependent] }))).toBeNull()
    expect(dependentsOf(new Error('offline'))).toBeNull()
  })
})

describe('withAnswers', () => {
  it('adds the answers of a new round to those already given', () => {
    expect(withAnswers({ each: { 'p#T2': 'drop' } }, { 'p#T3': 'remove' })).toEqual({ each: { 'p#T2': 'drop', 'p#T3': 'remove' } })
  })
})
