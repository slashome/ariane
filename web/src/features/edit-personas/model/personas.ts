import type { NodeSummary, PersonaDirectory } from '@/shared/api'
import { isWithinNode } from '@/shared/lib'

export function isPersonaId(id: string): boolean {
  return /^[a-z][a-z0-9-]*:[a-z][a-z0-9-]*$/.test(id)
}

export interface PersonaRow {
  id: string
  name: string
  description?: string
  from: string
  own: boolean
  used_by: string[]
}

function referenceNode(reference: string): string {
  const hash = reference.lastIndexOf('#')
  return hash < 0 ? '' : reference.slice(0, hash)
}

export function personaRows(summary: NodeSummary | undefined, directories: PersonaDirectory[]): PersonaRow[] {
  if (summary === undefined) {
    return []
  }
  const node = summary.path
  return Object.entries(summary.personas ?? {})
    .map(([id, persona]) => {
      const from = summary.personas_from?.[id] ?? node
      const declared = directories.find((directory) => directory.node === from)?.personas.find((entry) => entry.id === id)
      return {
        id,
        name: persona.name,
        ...(persona.description === undefined ? {} : { description: persona.description }),
        from,
        own: from === node,
        used_by: (declared?.used_by ?? []).filter((reference) => isWithinNode(referenceNode(reference), node)),
      }
    })
    .sort((left, right) => left.name.localeCompare(right.name))
}
