import type { BusySpec, CalendarBusy } from '@/shared/api'
import { formatDays, formatTime, fromCalendarBlock, weekdays, type Block } from './week-grid'

export interface BusySlot extends Block {
  label: string
  every: number
  since: string
}

const dayMilliseconds = 24 * 60 * 60 * 1000
const weekOrigin = Date.UTC(2000, 0, 3)
const maxPeriodWeeks = 520
const isDate = (text: string) => /^\d{4}-\d{2}-\d{2}$/.test(text)

export function newBusySlot(): BusySlot {
  return { days: ['mon'], from: 19 * 60, to: 22 * 60, label: '', every: 1, since: '' }
}

export function fromCalendarBusy(slot: CalendarBusy): BusySlot {
  return { ...fromCalendarBlock(slot), label: slot.label ?? '', every: slot.every, since: slot.since ?? '' }
}

export function toBusySpec(slot: BusySlot): BusySpec {
  const spec: BusySpec = { days: formatDays(slot.days), from: formatTime(slot.from), to: formatTime(slot.to) }
  if (slot.every !== 1) {
    spec.every = slot.every
  }
  if (slot.since !== '') {
    spec.since = slot.since
  }
  if (slot.label.trim() !== '') {
    spec.label = slot.label.trim()
  }
  return spec
}

export function sameBusy(first: BusySlot, second: BusySlot): boolean {
  return (
    first.from === second.from &&
    first.to === second.to &&
    first.label === second.label &&
    first.every === second.every &&
    first.since === second.since &&
    formatDays(first.days) === formatDays(second.days)
  )
}

export function describeBusy(slot: BusySlot): string {
  const every = slot.every > 1 ? ` every ${slot.every} weeks` : ''
  const since = slot.since === '' ? '' : ` since ${slot.since}`
  return `${formatDays(slot.days)} ${formatTime(slot.from)}–${formatTime(slot.to)}${every}${since}`
}

export function busyProblem(slot: BusySlot): string | null {
  if (!Number.isInteger(slot.every) || slot.every < 1) {
    return 'Repeat every 1 week or more'
  }
  if (slot.since !== '' && !isDate(slot.since)) {
    return 'The start date is not a date'
  }
  if (slot.every > 1 && slot.since === '') {
    return `Every ${slot.every} weeks needs a start date, to know which weeks`
  }
  return null
}

export function busyBlocker(slots: BusySlot[]): string | null {
  const problems = slots.flatMap((slot) => {
    const problem = busyProblem(slot)
    return problem === null ? [] : [`${describeBusy(slot)}: ${problem}`]
  })
  return problems.length === 0 ? null : `Cannot save: ${problems.join('; ')}`
}

function weekOf(date: string): number {
  const [year, month, day] = date.split('-').map(Number)
  return Math.floor((Date.UTC(year ?? 2000, (month ?? 1) - 1, day ?? 1) - weekOrigin) / dayMilliseconds / 7)
}

function greatestDivisor(first: number, second: number): number {
  return second === 0 ? first : greatestDivisor(second, first % second)
}

function appliesInWeek(slot: BusySlot, week: number): boolean {
  const anchor = isDate(slot.since) ? weekOf(slot.since) : 0
  const every = Math.max(1, slot.every)
  return (((week - anchor) % every) + every) % every === 0
}

function coveredMinutes(block: Block, taken: [number, number][]): number {
  const spans = taken
    .map(([from, to]): [number, number] => [Math.max(from, block.from), Math.min(to, block.to)])
    .filter(([from, to]) => from < to)
    .sort((first, second) => first[0] - second[0] || first[1] - second[1])
  let covered = 0
  let cursor = block.from
  for (const [from, to] of spans) {
    const start = Math.max(from, cursor)
    if (to > start) {
      covered += to - start
      cursor = to
    }
  }
  return covered
}

export function busyHours(blocks: Block[], slots: BusySlot[]): number {
  if (blocks.length === 0 || slots.length === 0) {
    return 0
  }
  const period = Math.min(
    maxPeriodWeeks,
    slots.reduce((least, slot) => {
      const every = Math.max(1, Math.floor(slot.every))
      return (least / greatestDivisor(least, every)) * every
    }, 1),
  )
  let minutes = 0
  for (let week = 0; week < period; week += 1) {
    for (const day of weekdays) {
      const taken = slots
        .filter((slot) => slot.days.includes(day) && appliesInWeek(slot, week))
        .map((slot): [number, number] => [slot.from, slot.to])
      if (taken.length === 0) {
        continue
      }
      for (const block of blocks.filter((entry) => entry.days.includes(day))) {
        minutes += coveredMinutes(block, taken)
      }
    }
  }
  return minutes / 60 / period
}
