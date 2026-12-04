import type { LucideIcon } from 'lucide-react'
import type { Range } from './highlight'

export interface Command {
  id: string
  group: string
  title: string
  hint?: string
  keywords?: string[]
  icon?: LucideIcon
  detail?: { text: string; ranges: readonly Range[] }
  searchOnly?: boolean
  matched?: boolean
  run?: (how: { shift: boolean }) => void
  shiftLabel?: string
  children?: Command[]
}
