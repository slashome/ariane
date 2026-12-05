import { makeQuestion } from '@/shared/api'
import { countOutside, nodeTally, tallyQuestions, waitingQuestionsLink } from './waiting-questions'

const waiting = [
  makeQuestion({ id: 'Q1', node: 'hermes', blocks: ['hermes#T1'] }),
  makeQuestion({ id: 'Q2', node: 'hermes/lib', blocks: [] }),
  makeQuestion({ id: 'Q3', node: 'hermes/lib', blocks: ['hermes/lib#T2', 'hermes/lib#T3'] }),
  makeQuestion({ id: 'Q4', node: 'hermes-other', blocks: [] }),
  makeQuestion({ id: 'Q5', node: 'perso', blocks: ['perso#T1'] }),
]

describe('tallyQuestions', () => {
  it('counts the questions and those that block something', () => {
    expect(tallyQuestions(waiting)).toEqual({ waiting: 5, blocking: 3 })
    expect(tallyQuestions([])).toEqual({ waiting: 0, blocking: 0 })
  })
})

describe('nodeTally', () => {
  it('counts the questions of the node and of its sub-nodes, never of a node that only shares its prefix', () => {
    expect(nodeTally(waiting, 'hermes')).toEqual({ waiting: 3, blocking: 2 })
    expect(nodeTally(waiting, 'hermes/lib')).toEqual({ waiting: 2, blocking: 1 })
  })

  it('counts nothing in a node no question is asked in', () => {
    expect(nodeTally(waiting, 'hermes/api')).toEqual({ waiting: 0, blocking: 0 })
  })
})

describe('countOutside', () => {
  it('counts the questions outside every given node', () => {
    expect(countOutside(waiting, ['hermes/lib', 'perso'])).toBe(2)
    expect(countOutside(waiting, ['hermes'])).toBe(2)
  })

  it('counts every question when no node is given, and none under the home node', () => {
    expect(countOutside(waiting, [])).toBe(5)
    expect(countOutside(waiting, [''])).toBe(0)
  })
})

describe('waitingQuestionsLink', () => {
  it('opens the open questions asked to the owner across the tree', () => {
    expect(waitingQuestionsLink(null)).toEqual({ pathname: '/questions', search: '?status=open&mine=1' })
  })

  it('scopes them to a node with its sub-nodes', () => {
    expect(waitingQuestionsLink('hermes/lib')).toEqual({
      pathname: '/questions',
      search: '?node=hermes%2Flib&descendants=1&status=open&mine=1',
    })
  })
})
