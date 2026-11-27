import { daysSince, today } from './age'

describe('daysSince', () => {
  it('counts whole days between two dates, null without a start', () => {
    expect(daysSince('2026-11-01', '2026-11-27')).toBe(26)
    expect(daysSince(null, '2026-11-27')).toBeNull()
    expect(daysSince('not-a-date', '2026-11-27')).toBeNull()
  })
})

describe('today', () => {
  it('formats a date as YYYY-MM-DD', () => {
    expect(today(new Date(2026, 10, 27))).toBe('2026-11-27')
  })
})
