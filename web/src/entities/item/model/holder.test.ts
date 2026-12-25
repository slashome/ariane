import { makeItem } from '@/shared/api'
import { availabilityLabel, holderLabel, holderOf } from './holder'

const people = { apollo: { name: 'Apollo Loxias' } }

describe('holder', () => {
  it('names a person from the directory, an undeclared handle as is', () => {
    expect(holderOf('apollo', people)).toEqual({ label: 'Apollo Loxias', full: 'apollo', agent: false })
    expect(holderOf('ghost', people).label).toBe('ghost')
  })

  it('shortens the session and the subagent of an agent, keeping the whole key aside', () => {
    expect(holderOf('agent:3f2a9c1e-77b0-4d1a', people)).toEqual({
      label: 'agent 3f2a9c1e…',
      full: 'agent:3f2a9c1e-77b0-4d1a',
      agent: true,
    })
    expect(holderOf('agent:s1/a7f3c9e2d4b1', people).label).toBe('agent s1/a7f3c9e2…')
  })

  it('says nothing for a task nobody holds', () => {
    expect(holderLabel(makeItem(), people)).toBeUndefined()
    expect(holderLabel(makeItem({ claimed_by: 'apollo' }), people)).toBe('Apollo Loxias')
  })

  it('puts every availability in words', () => {
    expect(availabilityLabel('available')).toBe('Available')
    expect(availabilityLabel('concurrent')).toBe('Concurrent with a held task')
  })
})
