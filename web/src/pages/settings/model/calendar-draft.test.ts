import { describe, expect, it } from 'vitest'
import type { Calendar } from '@/shared/api'
import { carrierOf, dayOffEntry, otherBlocks, refusedBlocks, requestsFor, sameDraft, savedDraft, withDayOff } from './calendar-draft'

const calendar: Calendar = {
  version: 1,
  timezone: 'Europe/Paris',
  days_off: [{ from: '2026-12-24', to: '2027-01-02' }],
  busy: [{ days: 'fri', weekdays: ['fri'], from: '19:00', to: '22:00', label: 'Choir', every: 2, since: '2026-12-11', hours: 1.5 }],
  nodes: {
    hermes: {
      focus: 0.6,
      blocks: [{ days: 'mon-fri', weekdays: ['mon', 'tue', 'wed', 'thu', 'fri'], from: '09:00', to: '18:00', hours: 45 }],
      days_off: [],
    },
    'daedalus/talos': {
      focus: 1,
      blocks: [{ days: 'tue,thu', weekdays: ['tue', 'thu'], from: '20:00', to: '23:00', hours: 6 }],
      days_off: [{ from: '2026-08-03', to: '2026-08-03' }],
    },
  },
}

describe('the saved calendar', () => {
  it('reads the globals and the node table as a draft', () => {
    expect(savedDraft(calendar, 'daedalus/talos')).toEqual({
      timezone: 'Europe/Paris',
      daysOff: ['2026-12-24..2027-01-02'],
      busy: [{ days: ['fri'], from: 1140, to: 1320, label: 'Choir', every: 2, since: '2026-12-11' }],
      node: { blocks: [{ days: ['tue', 'thu'], from: 1200, to: 1380 }], focus: 1, daysOff: ['2026-08-03'] },
    })
    expect(savedDraft(calendar, 'hermes/courier').node).toBeNull()
  })

  it('finds the node carrying the blocks, itself or its nearest ancestor', () => {
    expect(carrierOf(calendar, 'hermes/courier')).toBe('hermes')
    expect(carrierOf(calendar, 'daedalus/talos')).toBe('daedalus/talos')
    expect(carrierOf(calendar, 'slashome/ariane')).toBeNull()
  })

  it('greys the blocks of every other node', () => {
    expect(otherBlocks(calendar, 'daedalus/talos').map((entry) => entry.node)).toEqual(['hermes'])
  })
})

describe('the requests of a save', () => {
  const saved = savedDraft(calendar, 'daedalus/talos')
  const talos = { blocks: [{ days: ['tue' as const, 'thu' as const], from: 1200, to: 1380 }], focus: 1, daysOff: ['2026-08-03'] }

  it('sends only what changed, the node before the globals', () => {
    const draft = {
      ...saved,
      timezone: 'Europe/London',
      node: { ...talos, focus: 0.8, blocks: [...talos.blocks, { days: ['sat' as const], from: 600, to: 780 }] },
    }
    expect(requestsFor(saved, draft, 'daedalus/talos')).toEqual([
      {
        kind: 'change',
        change: {
          node: 'daedalus/talos',
          blocks: [
            { days: 'tue,thu', from: '20:00', to: '23:00' },
            { days: 'sat', from: '10:00', to: '13:00' },
          ],
          focus: 0.8,
        },
      },
      { kind: 'change', change: { timezone: 'Europe/London' } },
    ])
  })

  it('removes the table of a node left without blocks, and unsets a focus back to 1', () => {
    expect(requestsFor(saved, { ...saved, node: { ...talos, blocks: [] } }, 'daedalus/talos')).toEqual([
      { kind: 'remove', node: 'daedalus/talos' },
    ])
    const hermes = savedDraft(calendar, 'hermes')
    expect(requestsFor(hermes, { ...hermes, node: { blocks: [{ days: ['mon' as const, 'tue' as const, 'wed' as const, 'thu' as const, 'fri' as const], from: 540, to: 1080 }], focus: 1, daysOff: [] } }, 'hermes')).toEqual([{ kind: 'change', change: { node: 'hermes', focus: null } }])
  })

  it('creates the table of a node that had none', () => {
    const lib = savedDraft(calendar, 'hermes/courier')
    const draft = { ...lib, node: { blocks: [{ days: ['sat' as const], from: 600, to: 720 }], focus: 1, daysOff: [] } }
    expect(requestsFor(lib, draft, 'hermes/courier')).toEqual([
      { kind: 'change', change: { node: 'hermes/courier', blocks: [{ days: 'sat', from: '10:00', to: '12:00' }] } },
    ])
  })

  it('sends the busy slots of every node as a whole when one changes', () => {
    const lyre = { days: ['tue' as const, 'thu' as const], from: 1140, to: 1320, label: ' Lyre ', every: 1, since: '' }
    const draft = { ...saved, busy: [...saved.busy, lyre] }
    expect(sameDraft(saved, draft)).toBe(false)
    expect(requestsFor(saved, draft, 'daedalus/talos')).toEqual([
      {
        kind: 'change',
        change: {
          busy: [
            { days: 'fri', from: '19:00', to: '22:00', label: 'Choir', every: 2, since: '2026-12-11' },
            { days: 'tue,thu', from: '19:00', to: '22:00', label: 'Lyre' },
          ],
        },
      },
    ])
    expect(requestsFor(saved, { ...saved, busy: [] }, null)).toEqual([{ kind: 'change', change: { busy: [] } }])
  })

  it('treats an empty own table as no table', () => {
    const lib = savedDraft(calendar, 'hermes/courier')
    expect(sameDraft(lib, { ...lib, node: { blocks: [], focus: 1, daysOff: [] } })).toBe(true)
    expect(requestsFor(lib, { ...lib, node: { blocks: [], focus: 1, daysOff: [] } }, 'hermes/courier')).toEqual([])
  })
})

describe('days off', () => {
  it('writes a day or an ordered range, and keeps the list sorted without duplicates', () => {
    expect(dayOffEntry('2026-08-03', '')).toBe('2026-08-03')
    expect(dayOffEntry('2026-08-03', '2026-08-14')).toBe('2026-08-03..2026-08-14')
    expect(dayOffEntry('2026-08-14', '2026-08-03')).toBeNull()
    expect(dayOffEntry('', '')).toBeNull()
    expect(withDayOff(['2026-12-24', '2026-05-01'], '2026-05-01')).toEqual(['2026-05-01', '2026-12-24'])
  })
})

describe('a refused overlap', () => {
  it('names the block of this node and the block of the other, whichever side the server put them', () => {
    const problems = [
      { kind: 'overlap' as const, node: 'hermes', other: 'daedalus/talos', block: 0, other_block: 2, message: 'overlap' },
      { kind: 'unused' as const, node: 'x', message: 'no blocks' },
    ]
    expect(refusedBlocks(problems, 'daedalus/talos')).toEqual({ own: [2], others: [{ node: 'hermes', block: 0 }] })
    expect(refusedBlocks(problems, 'hermes')).toEqual({ own: [0], others: [{ node: 'daedalus/talos', block: 2 }] })
  })
})
