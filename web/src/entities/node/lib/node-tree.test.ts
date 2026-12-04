import type { NodeSummary } from '@/shared/api'
import { ancestorsOf, hasDescendants, nodeTree, visibleRows } from './node-tree'

const node = (path: string): NodeSummary => ({ path, items: 0, workflow: [] })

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

describe('visibleRows', () => {
  const nodes = ['hermes', 'hermes/agora', 'hermes/agora/stoa', 'hermes/courier', 'slashome', 'slashome/ariane'].map(node)

  it('hides every row below a collapsed node and keeps the guides of the rows left', () => {
    const rows = visibleRows(nodeTree(nodes), new Set(['hermes/agora', 'slashome']))
    expect(rows.map((row) => `${row.prefix}${row.name}`)).toEqual(['hermes', '├─ agora', '└─ courier', 'slashome'])
  })

  it('hides a subtree under a collapsed ancestor even when its own parent is expanded', () => {
    expect(visibleRows(nodeTree(nodes), new Set(['hermes'])).map((row) => row.node.path)).toEqual(['hermes', 'slashome', 'slashome/ariane'])
  })

  it('lists the ancestors of a node, nearest first', () => {
    const rows = nodeTree(nodes)
    expect(ancestorsOf(rows, 'hermes/agora/stoa')).toEqual(['hermes/agora', 'hermes'])
    expect(ancestorsOf(rows, 'hermes')).toEqual([])
    expect(ancestorsOf(rows, null)).toEqual([])
    expect(ancestorsOf(rows, 'unknown')).toEqual([])
  })
})
