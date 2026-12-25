import { makeItem } from '@/shared/api'
import { endsClaim, statusOptimism } from './status-change'

describe('statusOptimism', () => {
  it('ends a claim where it does not last, as the server does', () => {
    expect(['backlog', 'todo', 'done', 'dropped'].every((category) => endsClaim(category as never))).toBe(true)
    expect(['in_progress', 'waiting', 'blocked'].some((category) => endsClaim(category as never))).toBe(false)
    expect(endsClaim(null)).toBe(false)
  })

  it('clears the holder and the keys of waiting the move ends, and nothing else', () => {
    const held = makeItem({ status: 'doing', category: 'in_progress', claimed_by: 'apollo' })
    expect(statusOptimism(held, 'done', 'done')).toEqual({ status: 'done', category: 'done', claimed_by: null })
    expect(statusOptimism(held, 'review', 'waiting')).toEqual({ status: 'review', category: 'waiting' })
    const waiting = makeItem({ category: 'waiting', waiting_for: ['apollo'], waiting_on: 'review', waiting_since: '2026-12-01' })
    expect(statusOptimism(waiting, 'todo', 'todo')).toEqual({
      status: 'todo',
      category: 'todo',
      waiting_for: [],
      waiting_on: null,
      waiting_since: null,
    })
  })
})
