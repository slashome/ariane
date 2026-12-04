import type { NodeSummary } from '@/shared/api'
import { isWithinNode } from '@/shared/lib'

export interface TreeRow {
  node: NodeSummary
  prefix: string
  name: string
  depth: number
  hasChildren: boolean
  parent: string | null
}

function parentOf(path: string, paths: Set<string>): string | null {
  const segments = path.split('/')
  for (let length = segments.length - 1; length > 0; length -= 1) {
    const candidate = segments.slice(0, length).join('/')
    if (paths.has(candidate)) {
      return candidate
    }
  }
  return null
}

export function nodeTree(nodes: NodeSummary[]): TreeRow[] {
  const listed = nodes.filter((node) => node.path !== '').sort((left, right) => left.path.localeCompare(right.path))
  const paths = new Set(listed.map((node) => node.path))
  const children = new Map<string | null, NodeSummary[]>()
  for (const node of listed) {
    const parent = parentOf(node.path, paths)
    children.set(parent, [...(children.get(parent) ?? []), node])
  }
  const rows: TreeRow[] = []
  const walk = (parent: string | null, indent: string, depth: number) => {
    const siblings = children.get(parent) ?? []
    siblings.forEach((node, index) => {
      const last = index === siblings.length - 1
      rows.push({
        node,
        prefix: depth === 0 ? '' : `${indent}${last ? '└─ ' : '├─ '}`,
        name: parent === null ? node.path : node.path.slice(parent.length + 1),
        depth,
        hasChildren: children.has(node.path),
        parent,
      })
      walk(node.path, depth === 0 ? '' : `${indent}${last ? '   ' : '│  '}`, depth + 1)
    })
  }
  walk(null, '', 0)
  return rows
}

export function hasDescendants(nodes: NodeSummary[], path: string | null): boolean {
  return path !== null && nodes.some((node) => node.path !== path && isWithinNode(node.path, path))
}

export function visibleRows(rows: TreeRow[], collapsed: ReadonlySet<string>): TreeRow[] {
  const hidden = new Set<string>()
  return rows.filter((row) => {
    if (row.parent !== null && (hidden.has(row.parent) || collapsed.has(row.parent))) {
      hidden.add(row.node.path)
      return false
    }
    return true
  })
}

export function ancestorsOf(rows: TreeRow[], path: string | null): string[] {
  const parents = new Map(rows.map((row) => [row.node.path, row.parent]))
  const ancestors: string[] = []
  let parent = path === null ? null : (parents.get(path) ?? null)
  while (parent !== null) {
    ancestors.push(parent)
    parent = parents.get(parent) ?? null
  }
  return ancestors
}
