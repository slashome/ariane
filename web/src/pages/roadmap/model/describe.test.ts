import { heldBy } from './describe'
import { makeEpic, makeRelease, makeRoadmap, makeStory, planned } from './fixtures'
import { buildRows, type WorkBar } from './rows'

function barOf(worker: string, node = 'p'): WorkBar {
  const roadmap = makeRoadmap([makeRelease('0.1', [makeEpic(null, [makeStory(null, [planned('p#T1', 0, 4, 1, { worker, node })])])])])
  const work = buildRows(roadmap, ['task'])[0]?.work
  if (!work) {
    throw new Error('no work bar')
  }
  return work
}

describe('heldBy', () => {
  const directories: Record<string, Record<string, { name: string }>> = { p: { apollo: { name: 'Apollo Loxias' } } }
  const peopleOf = (node: string) => directories[node] ?? {}

  it('names nobody for the owner\'s work', () => {
    expect(heldBy(barOf('owner'), peopleOf)).toBeNull()
  })

  it('shortens an agent and keeps its whole key', () => {
    expect(heldBy(barOf('agent:5d2e7b10-77b0/a7f3c9e2d4b1'), peopleOf)).toEqual({
      label: 'agent 5d2e7b10…/a7f3c9e2…',
      full: 'agent:5d2e7b10-77b0/a7f3c9e2d4b1',
      agent: true,
    })
  })

  it('names a person from the directory of the work\'s own node, a stranger by handle', () => {
    expect(heldBy(barOf('apollo'), peopleOf)?.label).toBe('Apollo Loxias')
    expect(heldBy(barOf('apollo', 'q'), peopleOf)?.label).toBe('apollo')
  })
})
