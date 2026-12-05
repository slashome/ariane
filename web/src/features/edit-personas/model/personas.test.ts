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
    { node: 'hermes', personas: [{ id: 'hermes:dev', name: 'Développeur', used_by: ['hermes/lib#S1', 'hermes/site#S2'] }] },
    { node: 'hermes/lib', personas: [{ id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', used_by: [] }] },
  ]
  const lib: NodeSummary = {
    path: 'hermes/lib',
    items: 0,
    workflow: [],
    personas: { 'hermes:dev': { name: 'Développeur' }, 'lib:int': { name: 'Intégrateur', description: 'Wires the **library**.' } },
    personas_from: { 'hermes:dev': 'hermes', 'lib:int': 'hermes/lib' },
  }

  it('marks each persona own or inherited, and keeps the stories of the node', () => {
    expect(personaRows(lib, directories)).toEqual([
      { id: 'hermes:dev', name: 'Développeur', from: 'hermes', own: false, used_by: ['hermes/lib#S1'] },
      { id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', from: 'hermes/lib', own: true, used_by: [] },
    ])
  })

  it('gives nothing for an unknown node or one without personas', () => {
    expect(personaRows(undefined, directories)).toEqual([])
    expect(personaRows({ path: 'x', items: 0, workflow: [] }, directories)).toEqual([])
  })
})
