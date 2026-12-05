import type { NodeSummary, PersonaDirectory, RightDirectory, RoleDirectory } from '@/shared/api'
import { isWithinNode } from '@/shared/lib'

export type VocabularyKind = 'role' | 'persona' | 'right'

export function isVocabularyId(id: string): boolean {
  return /^[a-z][a-z0-9-]*(:[a-z][a-z0-9-]*)?$/.test(id)
}

export interface VocabularyRow {
  id: string
  name: string
  description?: string
  from: string
  own: boolean
}

export interface PersonaRow extends VocabularyRow {
  role: string | null
  used_by: string[]
}

export interface RoleRow extends VocabularyRow {
  rights: string[]
  personas: string[]
  used_by: string[]
}

export interface RightRow extends VocabularyRow {
  roles: string[]
}

function referenceNode(reference: string): string {
  const hash = reference.lastIndexOf('#')
  return hash < 0 ? '' : reference.slice(0, hash)
}

function storiesWithin(references: string[] | undefined, node: string): string[] {
  return (references ?? []).filter((reference) => isWithinNode(referenceNode(reference), node))
}

function rowsOf<E extends { id: string }, R extends VocabularyRow>(
  node: string,
  declared: Record<string, { name: string; description?: string }> | undefined,
  sources: Record<string, string> | undefined,
  entries: (from: string) => E[] | undefined,
  build: (base: VocabularyRow, entry: E | undefined) => R,
): R[] {
  return Object.entries(declared ?? {})
    .map(([id, value]) => {
      const from = sources?.[id] ?? node
      const base: VocabularyRow = {
        id,
        name: value.name,
        ...(value.description === undefined ? {} : { description: value.description }),
        from,
        own: from === node,
      }
      return build(
        base,
        entries(from)?.find((entry) => entry.id === id),
      )
    })
    .sort((left, right) => left.name.localeCompare(right.name))
}

export function personaRows(summary: NodeSummary | undefined, directories: PersonaDirectory[]): PersonaRow[] {
  if (summary === undefined) {
    return []
  }
  const node = summary.path
  return rowsOf(
    node,
    summary.personas,
    summary.personas_from,
    (from) => directories.find((directory) => directory.node === from)?.personas,
    (base, entry) => ({ ...base, role: summary.personas?.[base.id]?.role ?? null, used_by: storiesWithin(entry?.used_by, node) }),
  )
}

export function roleRows(summary: NodeSummary | undefined, directories: RoleDirectory[]): RoleRow[] {
  if (summary === undefined) {
    return []
  }
  const node = summary.path
  return rowsOf(
    node,
    summary.roles,
    summary.roles_from,
    (from) => directories.find((directory) => directory.node === from)?.roles,
    (base, entry) => ({
      ...base,
      rights: summary.roles?.[base.id]?.rights ?? [],
      personas: entry?.personas ?? [],
      used_by: storiesWithin(entry?.used_by, node),
    }),
  )
}

export function rightRows(summary: NodeSummary | undefined, directories: RightDirectory[]): RightRow[] {
  if (summary === undefined) {
    return []
  }
  return rowsOf(
    summary.path,
    summary.rights,
    summary.rights_from,
    (from) => directories.find((directory) => directory.node === from)?.rights,
    (base, entry) => ({ ...base, roles: entry?.roles ?? [] }),
  )
}

export function labelsOf(declared: Record<string, { name: string }> | undefined, ids: string[]): string[] {
  return ids.map((id) => declared?.[id]?.name ?? id)
}
