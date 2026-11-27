import type { Item, Question } from './types'

// An item with every field set, for tests: a live task of node `p` unless `overrides` say otherwise.
export function makeItem(overrides: Partial<Item> = {}): Item {
  const id = overrides.id ?? 'T001'
  const node = overrides.node ?? 'p'
  return {
    node,
    id,
    reference: id === null ? null : `${node}#${id}`,
    title: id,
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
    type: null,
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
    version: 1,
    path: `tree/${node}/tasks/${id}.md`,
    ...overrides,
  }
}

// A question with every field set, for tests: an open one asking `slashome` in node `p`.
export function makeQuestion(overrides: Partial<Question> = {}): Question {
  const id = overrides.id ?? 'Q1'
  const node = overrides.node ?? 'p'
  return {
    node,
    id,
    reference: id === null ? null : `${node}#${id}`,
    title: 'Which id?',
    status: 'open',
    asked_to: ['slashome'],
    asked_by: null,
    created: '2026-11-01',
    options: [],
    recommended: null,
    answer: null,
    answered: null,
    outcome: [],
    parent: null,
    blocks: [],
    refs: [],
    path: `tree/${node}/questions/${id}.md`,
    ...overrides,
  }
}
