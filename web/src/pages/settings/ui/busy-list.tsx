import { Plus, Trash2, TriangleAlert } from 'lucide-react'
import { cn } from '@/shared/lib'
import { Button, Input } from '@/shared/ui'
import { busyProblem, newBusySlot, type BusySlot } from '../model/busy'
import { formatHours, sortDays, weekdays, weeklyHours, type Weekday } from '../model/week-grid'
import { halfHours, TimeSelect } from './time-select'

function replacedSlot(slots: BusySlot[], index: number, slot: BusySlot | null): BusySlot[] {
  return slot === null ? slots.filter((_, at) => at !== index) : slots.map((entry, at) => (at === index ? slot : entry))
}

function toggled(slot: BusySlot, day: Weekday): BusySlot {
  const days = slot.days.includes(day) ? slot.days.filter((entry) => entry !== day) : sortDays([...slot.days, day])
  return days.length === 0 ? slot : { ...slot, days }
}

function BusyRow({ slot, index, onChange }: { slot: BusySlot; index: number; onChange: (slot: BusySlot | null) => void }) {
  const name = `busy slot ${index + 1}`
  const problem = busyProblem(slot)
  return (
    <li data-invalid={problem !== null || undefined} className={cn('space-y-1 rounded-md border border-border px-2 py-1', problem !== null && 'border-amber-500 border-dashed')}>
      <div className="flex flex-wrap items-center gap-2">
        <div role="group" aria-label={`Days of ${name}`} className="inline-flex overflow-hidden rounded-md border border-border">
          {weekdays.map((day) => (
            <button
              key={day}
              type="button"
              aria-pressed={slot.days.includes(day)}
              onClick={() => onChange(toggled(slot, day))}
              className={cn(
                'w-8 py-0.5 text-[11px] capitalize text-muted-foreground hover:bg-muted',
                slot.days.includes(day) && 'bg-primary text-primary-foreground hover:bg-primary',
              )}
            >
              {day.slice(0, 2)}
            </button>
          ))}
        </div>
        <TimeSelect
          label={`Start of ${name}`}
          value={slot.from}
          choices={halfHours.filter((minute) => minute < slot.to)}
          onChange={(from) => onChange({ ...slot, from })}
        />
        <span className="text-xs text-muted-foreground">to</span>
        <TimeSelect label={`End of ${name}`} value={slot.to} choices={halfHours.filter((minute) => minute > slot.from)} onChange={(to) => onChange({ ...slot, to })} />
        <Input
          aria-label={`Label of ${name}`}
          placeholder="What it is"
          value={slot.label}
          onChange={(event) => onChange({ ...slot, label: event.target.value })}
          className="h-7 w-36 text-xs"
        />
        <button
          type="button"
          aria-label={`Remove ${name}`}
          onClick={() => onChange(null)}
          className="ml-auto rounded p-1 text-muted-foreground hover:bg-muted hover:text-foreground"
        >
          <Trash2 className="size-3.5" aria-hidden />
        </button>
      </div>
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <span>every</span>
        <Input
          type="number"
          aria-label={`Weeks between two ${name}`}
          min={1}
          step={1}
          value={slot.every}
          onChange={(event) => onChange({ ...slot, every: Number(event.target.value) })}
          className="h-7 w-16 text-xs"
        />
        <span>{slot.every === 1 ? 'week' : 'weeks'}, from</span>
        <Input
          type="date"
          aria-label={`First day of ${name}`}
          value={slot.since}
          onChange={(event) => onChange({ ...slot, since: event.target.value })}
          className="h-7 w-40 text-xs"
        />
        <span className="font-mono">{formatHours(weeklyHours([slot]) / Math.max(1, slot.every))} h / week</span>
      </div>
      {problem !== null && (
        <p className="flex items-start gap-1.5 text-xs text-amber-700 dark:text-amber-300">
          <TriangleAlert className="mt-px size-3.5 shrink-0" aria-hidden />
          {problem}
        </p>
      )}
    </li>
  )
}

export function BusyList({ slots, onChange }: { slots: BusySlot[]; onChange: (slots: BusySlot[]) => void }) {
  return (
    <div className="space-y-2" role="group" aria-label="Busy slots of every node">
      <p className="text-sm font-medium">Busy slots of every node</p>
      <p className="text-xs text-muted-foreground">Time taken every week, or one week in several: no node is worked on then, whatever its blocks say.</p>
      {slots.length === 0 ? (
        <p className="text-xs text-muted-foreground">None</p>
      ) : (
        <ul aria-label="Busy slots" className="space-y-1.5">
          {slots.map((slot, index) => (
            <BusyRow key={index} slot={slot} index={index} onChange={(next) => onChange(replacedSlot(slots, index, next))} />
          ))}
        </ul>
      )}
      <Button size="sm" variant="outline" onClick={() => onChange([...slots, newBusySlot()])}>
        <Plus className="size-4" aria-hidden />
        Add a busy slot
      </Button>
    </div>
  )
}
