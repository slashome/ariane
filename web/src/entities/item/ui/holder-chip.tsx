import { Bot, UserRound } from 'lucide-react'
import type { Person } from '@/shared/api'
import { cn } from '@/shared/lib'
import { holderOf } from '../model/holder'

export function HolderChip({ holder, people, className }: { holder: string; people: Record<string, Person>; className?: string }) {
  const { label, full, agent } = holderOf(holder, people)
  const Icon = agent ? Bot : UserRound
  return (
    <span
      title={`Held by ${full}`}
      className={cn(
        'inline-flex max-w-full items-center gap-1 rounded bg-sky-500/15 px-1.5 py-0.5 text-[11px] text-sky-700 dark:text-sky-300',
        className,
      )}
    >
      <Icon className="size-3 shrink-0" aria-hidden />
      <span className="sr-only">Held by </span>
      <span className="truncate">{label}</span>
    </span>
  )
}
