import type { NodeSummary } from '@/shared/api'
import { ancestorsOf, hasDescendants, nodeTree, visibleRows } from './node-tree'

const node = (path: string): NodeSummary => ({ path, items: 0, workflow: [] })

describe('nodeTree', () => {
  const nodes = ['', 'slashome', 'cmc/cmc-lib', 'cmc', 'cmc/cmc-frontend', 'cmc/cmc-frontend/workspace', 'slashome/ariane', 'atlas/loop'].map(node)

  it('draws the nodes as a tree, children under their nearest parent node', () => {
    expect(nodeTree(nodes).map((row) => `${row.prefix}${row.name}`)).toEqual([
      'atlas/loop',
      'cmc',
      '├─ cmc-frontend',
      '│  └─ workspace',
      '└─ cmc-lib',
      'slashome',
      '└─ ariane',
    ])
  })

  it('tells which nodes have sub-nodes', () => {
    const rows = nodeTree(nodes)
    expect(rows.filter((row) => row.hasChildren).map((row) => row.node.path)).toEqual(['cmc', 'cmc/cmc-frontend', 'slashome'])
    expect(hasDescendants(nodes, 'cmc')).toBe(true)
    expect(hasDescendants(nodes, 'cmc/cmc-lib')).toBe(false)
    expect(hasDescendants(nodes, '')).toBe(true)
    expect(hasDescendants(nodes, null)).toBe(false)
  })
})

describe('visibleRows', () => {
  const nodes = ['cmc', 'cmc/cmc-frontend', 'cmc/cmc-frontend/workspace', 'cmc/cmc-lib', 'slashome', 'slashome/ariane'].map(node)

  it('hides every row below a collapsed node and keeps the guides of the rows left', () => {
    const rows = visibleRows(nodeTree(nodes), new Set(['cmc/cmc-frontend', 'slashome']))
    expect(rows.map((row) => `${row.prefix}${row.name}`)).toEqual(['cmc', '├─ cmc-frontend', '└─ cmc-lib', 'slashome'])
  })

  it('hides a subtree under a collapsed ancestor even when its own parent is expanded', () => {
    expect(visibleRows(nodeTree(nodes), new Set(['cmc'])).map((row) => row.node.path)).toEqual(['cmc', 'slashome', 'slashome/ariane'])
  })

  it('lists the ancestors of a node, nearest first', () => {
    const rows = nodeTree(nodes)
    expect(ancestorsOf(rows, 'cmc/cmc-frontend/workspace')).toEqual(['cmc/cmc-frontend', 'cmc'])
    expect(ancestorsOf(rows, 'cmc')).toEqual([])
    expect(ancestorsOf(rows, null)).toEqual([])
    expect(ancestorsOf(rows, 'unknown')).toEqual([])
  })
})
