import type { NodeSummary, PersonaDirectory } from '@/shared/api'
import { isPersonaId, personaRows } from './personas'

describe('isPersonaId', () => {
  it('reads a group and a role in lower case', () => {
    expect(isPersonaId('user:rh')).toBe(true)
    expect(isPersonaId('rh')).toBe(false)
    expect(isPersonaId('User:rh')).toBe(false)
    expect(isPersonaId('user:')).toBe(false)
  })
})

describe('personaRows', () => {
  const directories: PersonaDirectory[] = [
    { node: 'cmc', personas: [{ id: 'cmc:dev', name: 'Développeur', used_by: ['cmc/lib#S1', 'cmc/site#S2'] }] },
    { node: 'cmc/lib', personas: [{ id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', used_by: [] }] },
  ]
  const lib: NodeSummary = {
    path: 'cmc/lib',
    items: 0,
    workflow: [],
    personas: { 'cmc:dev': { name: 'Développeur' }, 'lib:int': { name: 'Intégrateur', description: 'Wires the **library**.' } },
    personas_from: { 'cmc:dev': 'cmc', 'lib:int': 'cmc/lib' },
  }

  it('marks each persona own or inherited, and keeps the stories of the node', () => {
    expect(personaRows(lib, directories)).toEqual([
      { id: 'cmc:dev', name: 'Développeur', from: 'cmc', own: false, used_by: ['cmc/lib#S1'] },
      { id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', from: 'cmc/lib', own: true, used_by: [] },
    ])
  })

  it('gives nothing for an unknown node or one without personas', () => {
    expect(personaRows(undefined, directories)).toEqual([])
    expect(personaRows({ path: 'x', items: 0, workflow: [] }, directories)).toEqual([])
  })
})
