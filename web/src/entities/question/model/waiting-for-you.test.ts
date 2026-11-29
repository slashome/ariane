import { makeQuestion } from '@/shared/api'
import { waitingForYou } from './waiting-for-you'

describe('waitingForYou', () => {
  it('keeps only the open questions asked to the handle', () => {
    const mine = makeQuestion({ id: 'Q1', asked_to: ['slashome'] })
    const other = makeQuestion({ id: 'Q2', asked_to: ['keyvan'] })
    const answered = makeQuestion({ id: 'Q3', asked_to: ['slashome'], status: 'answered' })
    expect(waitingForYou([mine, other, answered], 'slashome').map((question) => question.id)).toEqual(['Q1'])
  })

  it('keeps nothing when nobody declared who uses the interface', () => {
    const question = makeQuestion({ id: 'Q1', asked_to: ['slashome'] })
    expect(waitingForYou([question], null)).toEqual([])
  })

  it('puts the question blocking the most items first, the oldest first among ties', () => {
    const fewBlocked = makeQuestion({ id: 'Q1', created: '2026-11-20', blocks: ['p#T1'] })
    const manyBlocked = makeQuestion({ id: 'Q2', created: '2026-11-25', blocks: ['p#T2', 'p#T3'] })
    const older = makeQuestion({ id: 'Q3', created: '2026-11-01', blocks: ['p#T4'] })
    const ids = waitingForYou([fewBlocked, manyBlocked, older], 'slashome', '2026-11-27').map((question) => question.id)
    expect(ids).toEqual(['Q2', 'Q3', 'Q1'])
  })
})
