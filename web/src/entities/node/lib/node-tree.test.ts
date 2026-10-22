import type { NodeSummary } from '@/shared/api'
import { hasDescendants, nodeTree } from './node-tree'

const node = (path: string): NodeSummary => ({ path, has_index: true, items: 0, workflow: [] })

describe('nodeTree', () => {
  const nodes = ['', 'slashome', 'hermes/courier', 'hermes', 'hermes/agora', 'hermes/agora/stoa', 'slashome/ariane', 'argos/lyre'].map(node)

  it('draws the nodes as a tree, children under their nearest parent node', () => {
    expect(nodeTree(nodes).map((row) => `${row.prefix}${row.name}`)).toEqual([
      'argos/lyre',
      'hermes',
      '├─ agora',
      '│  └─ workspace',
      '└─ courier',
      'slashome',
      '└─ ariane',
    ])
  })

  it('tells which nodes have sub-nodes', () => {
    const rows = nodeTree(nodes)
    expect(rows.filter((row) => row.hasChildren).map((row) => row.node.path)).toEqual(['hermes', 'hermes/agora', 'slashome'])
    expect(hasDescendants(nodes, 'hermes')).toBe(true)
    expect(hasDescendants(nodes, 'hermes/courier')).toBe(false)
    expect(hasDescendants(nodes, '')).toBe(true)
    expect(hasDescendants(nodes, null)).toBe(false)
  })
})
