import type { Estimate, Item, MatrixColumns, NodeSummary } from '@/shared/api'
import { cardStats } from './card-stats'

function item(overrides: Partial<Item>): Item {
  return {
    node: 'acme/web',
    id: 'T001',
    title: 'Ship',
    kind: 'task',
    archived: false,
    status: 'todo',
    category: 'todo',
    size: null,
    impact: null,
    priority: null,
    rank: null,
    created: null,
    closed: null,
    reference: null,
    type: null,
    roles: [],
    personas: [],
    release: null,
    effective_release: null,
    estimate: null,
    parent: null,
    epic: null,
    depends_on: [],
    external: [],
    branches: [],
    pull_requests: [],
    waiting_for: [],
    waiting_on: null,
    waiting_since: null,
    claimed_by: null,
    touches: [],
    excludes: [],
    history: [],
    version: 1,
    path: 'tree/acme/web/tasks/T001.md',
    ...overrides,
  }
}

function hours(hours: number): Estimate {
  return { hours, remaining_hours: hours, test_hours: 0, remaining_test_hours: 0, tester: 'owner', basis: 'size', size: null, parts: 1, guessed: 0 }
}

const matrix: MatrixColumns = {
  carrier: null,
  week_hours: 40,
  quick_win_columns: 2,
  columns: [
    { label: '≤ 1 week', weeks: 1, hours: 40 },
    { label: '≤ 2 weeks', weeks: 2, hours: 80 },
    { label: '≤ 1 month', weeks: 4, hours: 160 },
    { label: '≤ 1 quarter', weeks: 13, hours: 520 },
    { label: 'more', weeks: null, hours: null },
  ],
}

const items = [
  item({ id: 'T001', estimate: hours(2), impact: 'high', priority: 'low' }),
  item({ id: 'T002', estimate: hours(70), impact: 'high', priority: 'high', path: 'b' }),
  item({ id: 'E002', kind: 'epic', estimate: hours(120), impact: 'high', path: 'c' }),
  item({ id: 'T004', estimate: hours(2), impact: 'high', category: 'done', status: 'done', path: 'd' }),
  item({ id: 'T008', estimate: hours(4), impact: 'high', parent: 'acme/web#S001', path: 'i' }),
  item({ id: 'T005', category: 'blocked', status: 'blocked', path: 'e' }),
  item({ id: 'T006', category: 'todo', archived: true, path: 'f' }),
  item({ node: 'acme/web-legacy', id: 'T007', category: 'blocked', status: 'blocked', path: 'g' }),
  item({ node: 'acme/web/api', id: 'R001', kind: 'reflexion', category: null, status: 'open', path: 'h' }),
]

const nodes: NodeSummary[] = [
  { path: 'acme/web', items: 6, workflow: [], last_change: '2030-01-05', matrix },
  { path: 'acme/web/api', items: 1, workflow: [], last_change: '2030-02-01' },
  { path: 'acme/web-legacy', items: 1, workflow: [], last_change: '2031-01-01' },
]

describe('cardStats', () => {
  const stats = cardStats(items, nodes, 'acme/web')

  it('counts live items of the node and its descendants by category', () => {
    expect(stats.counts).toEqual({ backlog: 0, todo: 4, in_progress: 0, waiting: 0, blocked: 1, done: 1, dropped: 0 })
    expect(stats.total).toBe(6)
  })

  it('lists open quick wins of the matrix, highest priority first', () => {
    expect(stats.quickWins.map((entry) => entry.id)).toEqual(['T002', 'T001'])
  })

  it('lists quick wins in their manual order before their priority', () => {
    const ranked = items.map((entry) => (entry.id === 'T001' ? { ...entry, rank: 1000 } : entry))
    expect(cardStats(ranked, nodes, 'acme/web').quickWins.map((entry) => entry.id)).toEqual(['T001', 'T002'])
  })

  it('lists blockers and takes the latest change among descendants only', () => {
    expect(stats.blockers.map((entry) => entry.id)).toEqual(['T005'])
    expect(stats.lastChange).toBe('2030-02-01')
  })

  it('counts the tasks held and the tasks anyone may take', () => {
    const tasks = [
      item({ id: 'T1', claimed_by: 'apollo', category: 'in_progress', availability: 'claimed' }),
      item({ id: 'T2', availability: 'available' }),
      item({ id: 'T3', availability: 'concurrent' }),
      item({ id: 'T4', availability: 'available', archived: true }),
    ]
    const counted = cardStats(tasks, nodes, 'acme/web')
    expect(counted.held).toBe(1)
    expect(counted.available).toBe(1)
  })
})
