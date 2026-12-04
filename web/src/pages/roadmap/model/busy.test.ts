import { describe, expect, it } from 'vitest'
import { busyBlocker, busyHours, busyProblem, fromCalendarBusy, newBusySlot, toBusySpec, type BusySlot } from './busy'
import { focusSummary, type Block } from './week-grid'

const choir: BusySlot = { days: ['fri'], from: 19 * 60, to: 22 * 60, label: 'Choir', every: 2, since: '2026-12-11' }
const lyre: BusySlot = { days: ['tue', 'thu'], from: 19 * 60, to: 22 * 60, label: 'Lyre', every: 1, since: '' }
const evenings: Block = { days: ['tue', 'wed', 'thu', 'fri'], from: 18 * 60, to: 21 * 60 }

describe('a busy slot', () => {
  it('reads the server slot and writes back only what differs from the defaults', () => {
    const slot = fromCalendarBusy({ days: 'tue,thu', weekdays: ['tue', 'thu'], from: '19:00', to: '22:00', label: null, every: 1, since: null, hours: 6 })
    expect(slot).toEqual({ ...lyre, label: '' })
    expect(toBusySpec(slot)).toEqual({ days: 'tue,thu', from: '19:00', to: '22:00' })
    expect(toBusySpec(choir)).toEqual({ days: 'fri', from: '19:00', to: '22:00', label: 'Choir', every: 2, since: '2026-12-11' })
    expect(newBusySlot()).toEqual({ days: ['mon'], from: 1140, to: 1320, label: '', every: 1, since: '' })
  })

  it('needs a start date to repeat less than every week, and a whole number of weeks', () => {
    expect(busyProblem(choir)).toBeNull()
    expect(busyProblem({ ...choir, since: '' })).toBe('Every 2 weeks needs a start date, to know which weeks')
    expect(busyProblem({ ...choir, every: 0 })).toBe('Repeat every 1 week or more')
    expect(busyBlocker([lyre, { ...choir, since: '' }])).toBe(
      'Cannot save: fri 19:00–22:00 every 2 weeks: Every 2 weeks needs a start date, to know which weeks',
    )
    expect(busyBlocker([lyre, choir])).toBeNull()
  })
})

describe('the hours busy slots take', () => {
  it('takes the overlap off every week, and half of it for a slot every two weeks', () => {
    expect(busyHours([evenings], [lyre])).toBe(4)
    expect(busyHours([evenings], [choir])).toBe(1)
    expect(busyHours([evenings], [lyre, choir])).toBe(5)
    expect(busyHours([], [lyre])).toBe(0)
  })

  it('counts an hour taken by two slots once', () => {
    const block: Block = { days: ['mon'], from: 9 * 60, to: 13 * 60 }
    const first: BusySlot = { days: ['mon'], from: 10 * 60, to: 12 * 60, label: '', every: 1, since: '' }
    const second: BusySlot = { days: ['mon'], from: 11 * 60, to: 13 * 60, label: '', every: 2, since: '2026-12-07' }
    expect(busyHours([block], [first, second])).toBe(2.5)
  })

  it('shows them in the weekly summary', () => {
    expect(focusSummary(12, 0.5, 5)).toBe('12 h of blocks − 5 h busy on average × 0.5 = 3.5 h of focused work per week')
    expect(focusSummary(12, 0.5)).toBe('12 h of blocks × 0.5 = 6 h of focused work per week')
  })
})
