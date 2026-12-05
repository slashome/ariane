import { isFeatureOn } from '@/entities/node'
import type { NodeSummary } from '@/shared/api'
import { displayNode } from '@/shared/lib'

export interface InheritedRow {
  label: string
  value: string
}

function origin(node: string, from: string | null | undefined, none: string): string {
  if (from === null || from === undefined) {
    return none
  }
  if (from === node) {
    return 'own'
  }
  return from === '' ? 'from the home node' : `from ${displayNode(from)}`
}

function counted(node: string, sources: Record<string, string> | undefined): string {
  const counts = new Map<string, number>()
  for (const from of Object.values(sources ?? {})) {
    const label = origin(node, from, 'default')
    counts.set(label, (counts.get(label) ?? 0) + 1)
  }
  if (counts.size === 0) {
    return 'none'
  }
  return [...counts.entries()]
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([label, count]) => `${count} ${label}`)
    .join(', ')
}

export function inheritedSummary(summary: NodeSummary): InheritedRow[] {
  const node = summary.path
  const own = Object.values(summary.estimates_from ?? {}).filter((from) => from === node).length
  const inherited = Object.values(summary.estimates_from ?? {}).filter((from) => from !== null && from !== node).length
  const rows: InheritedRow[] = [
    { label: 'Workflow', value: origin(node, summary.workflow_from, 'default') },
    { label: 'Releases', value: origin(node, summary.releases_from, 'none') },
    { label: 'Sizes', value: own + inherited === 0 ? 'default' : `${own} own, ${inherited} inherited, the rest default` },
    { label: 'Tracker', value: origin(node, summary.tracker_from, 'none') },
    { label: 'People', value: counted(node, summary.people_from) },
  ]
  if (summary.features !== undefined && isFeatureOn(summary.features, 'stories.roles')) {
    rows.push({ label: 'Rights', value: counted(node, summary.rights_from) })
    rows.push({ label: 'Roles', value: counted(node, summary.roles_from) })
  }
  if (summary.features !== undefined && isFeatureOn(summary.features, 'stories.personas')) {
    rows.push({ label: 'Personas', value: counted(node, summary.personas_from) })
  }
  return rows
}
