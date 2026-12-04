import { makeQuestion } from '@/shared/api'
import { filterQuestions, groupByNode } from './questions'

describe('filterQuestions', () => {
  const open = makeQuestion({ id: 'Q1', status: 'open', asked_to: ['slashome'] })
  const answered = makeQuestion({ id: 'Q2', status: 'answered', asked_to: ['keyvan'] })

  it('keeps every status without a filter', () => {
    expect(filterQuestions([open, answered], { status: null, mine: false, handle: 'slashome' })).toEqual([open, answered])
  })

  it('filters by status', () => {
    expect(filterQuestions([open, answered], { status: 'answered', mine: false, handle: 'slashome' })).toEqual([answered])
  })

  it('keeps only the questions asked to the handle when mine is set', () => {
    expect(filterQuestions([open, answered], { status: null, mine: true, handle: 'slashome' })).toEqual([open])
  })
})

describe('groupByNode', () => {
  it('groups by node in natural order, the home node labelled', () => {
    const home = makeQuestion({ id: 'Q1', node: '' })
    const p = makeQuestion({ id: 'Q2', node: 'p' })
    const p9 = makeQuestion({ id: 'Q3', node: 'p/sub9' })
    const p10 = makeQuestion({ id: 'Q4', node: 'p/sub10' })
    const groups = groupByNode([home, p10, p9, p])
    expect(groups.map((group) => [group.label, group.items.map((item) => item.id)])).toEqual([
      ['p', ['Q2']],
      ['p/sub9', ['Q3']],
      ['p/sub10', ['Q4']],
      ['Home', ['Q1']],
    ])
  })
})
