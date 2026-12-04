import { makeItem } from '@/shared/api'
import { cycle, missingFields, triageOrder } from './triage'

const levels = ['low', 'medium', 'high']

describe('triageOrder', () => {
  it('triages by priority, then impact, then the smallest size, unset last', () => {
    const items = [
      makeItem({ id: 'T1', priority: 'low', impact: 'high', size: 1 }),
      makeItem({ id: 'T2', priority: 'high', impact: 'low', size: 8 }),
      makeItem({ id: 'T3', priority: 'high', impact: 'high', size: 5 }),
      makeItem({ id: 'T4', priority: 'high', impact: 'high', size: 2 }),
      makeItem({ id: 'T5', created: '2026-01-01' }),
    ]
    expect(triageOrder(items, levels).map((item) => item.id)).toEqual(['T4', 'T3', 'T2', 'T1', 'T5'])
  })
})

describe('triage helpers', () => {
  it('cycles a field through its vocabulary and back to unset', () => {
    expect(cycle(levels, null)).toBe('low')
    expect(cycle(levels, 'medium')).toBe('high')
    expect(cycle(levels, 'high')).toBeNull()
  })

  it('names the fields still to decide', () => {
    expect(missingFields(makeItem({ priority: 'low' }))).toEqual(['impact', 'size'])
  })
})
