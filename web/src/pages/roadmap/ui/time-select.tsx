import { NativeSelect } from '@/shared/ui'
import { dayMinutes, formatTime, snapMinutes } from '../model/week-grid'

export const halfHours = Array.from({ length: dayMinutes / snapMinutes + 1 }, (_, index) => index * snapMinutes)

export function TimeSelect({ label, value, choices, onChange }: { label: string; value: number; choices: number[]; onChange: (minute: number) => void }) {
  const options = choices.includes(value) ? choices : [...choices, value].sort((a, b) => a - b)
  return (
    <NativeSelect aria-label={label} value={value} onChange={(event) => onChange(Number(event.target.value))} className="h-7 w-24 font-mono text-xs">
      {options.map((minute) => (
        <option key={minute} value={minute}>
          {formatTime(minute)}
        </option>
      ))}
    </NativeSelect>
  )
}
