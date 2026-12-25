import type { Availability, Item, Person } from '@/shared/api'

const agentPrefix = 'agent:'
const shownLength = 8

export interface Holder {
  label: string
  full: string
  agent: boolean
}

function shortened(part: string): string {
  return part.length > shownLength ? `${part.slice(0, shownLength)}…` : part
}

export function holderOf(holder: string, people: Record<string, Person>): Holder {
  if (!holder.startsWith(agentPrefix)) {
    return { label: people[holder]?.name ?? holder, full: holder, agent: false }
  }
  const [session = '', agent] = holder.slice(agentPrefix.length).split('/')
  const label = agent === undefined ? `agent ${shortened(session)}` : `agent ${shortened(session)}/${shortened(agent)}`
  return { label, full: holder, agent: true }
}

export function holderLabel(item: Pick<Item, 'claimed_by'>, people: Record<string, Person>): string | undefined {
  return item.claimed_by === null ? undefined : holderOf(item.claimed_by, people).label
}

const availabilityLabels: Record<Availability, string> = {
  available: 'Available',
  claimed: 'Claimed',
  in_progress: 'In progress, holder not named',
  not_open: 'Waiting or blocked',
  not_ready: 'Not ready',
  concurrent: 'Concurrent with a held task',
  closed: 'Closed',
}

export function availabilityLabel(availability: Availability): string {
  return availabilityLabels[availability]
}
