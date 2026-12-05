import type { NodeSummary, PersonaDirectory, RightDirectory, RoleDirectory } from '@/shared/api'
import { isVocabularyId, labelsOf, personaRows, rightRows, roleRows } from './vocabulary'

describe('isVocabularyId', () => {
  it('reads a name in lower case, after an optional group', () => {
    expect(isVocabularyId('member')).toBe(true)
    expect(isVocabularyId('user:rh')).toBe(true)
    expect(isVocabularyId('User:rh')).toBe(false)
    expect(isVocabularyId('user:')).toBe(false)
    expect(isVocabularyId('a:b:c')).toBe(false)
  })
})

describe('the rows of a node', () => {
  const personas: PersonaDirectory[] = [
    { node: 'hermes', personas: [{ id: 'hermes:dev', name: 'Développeur', role: 'dev', used_by: ['hermes/lib#S1', 'hermes/site#S2'] }] },
    { node: 'hermes/lib', personas: [{ id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', role: null, used_by: [] }] },
  ]
  const roles: RoleDirectory[] = [{ node: 'hermes', roles: [{ id: 'dev', name: 'Dev', rights: ['deploy'], personas: ['hermes:dev'], used_by: ['hermes/lib#S1', 'hermes/site#S3'] }] }]
  const rights: RightDirectory[] = [{ node: 'hermes', rights: [{ id: 'deploy', name: 'Déployer', roles: ['dev'] }] }]
  const lib: NodeSummary = {
    path: 'hermes/lib',
    items: 0,
    workflow: [],
    rights: { deploy: { name: 'Déployer' } },
    rights_from: { deploy: 'hermes' },
    roles: { dev: { name: 'Dev', rights: ['deploy'] } },
    roles_from: { dev: 'hermes' },
    personas: { 'hermes:dev': { name: 'Développeur', role: 'dev' }, 'lib:int': { name: 'Intégrateur', description: 'Wires the **library**.' } },
    personas_from: { 'hermes:dev': 'hermes', 'lib:int': 'hermes/lib' },
  }

  it('marks each persona own or inherited, with its role and the stories of the node', () => {
    expect(personaRows(lib, personas)).toEqual([
      { id: 'hermes:dev', name: 'Développeur', from: 'hermes', own: false, role: 'dev', used_by: ['hermes/lib#S1'] },
      { id: 'lib:int', name: 'Intégrateur', description: 'Wires the **library**.', from: 'hermes/lib', own: true, role: null, used_by: [] },
    ])
  })

  it('gives each role its rights, its personas and the stories of the node', () => {
    expect(roleRows(lib, roles)).toEqual([
      { id: 'dev', name: 'Dev', from: 'hermes', own: false, rights: ['deploy'], personas: ['hermes:dev'], used_by: ['hermes/lib#S1'] },
    ])
    expect(labelsOf(lib.rights, ['deploy', 'gone'])).toEqual(['Déployer', 'gone'])
  })

  it('gives each right the roles holding it', () => {
    expect(rightRows(lib, rights)).toEqual([{ id: 'deploy', name: 'Déployer', from: 'hermes', own: false, roles: ['dev'] }])
  })

  it('gives nothing for an unknown node or one without them', () => {
    expect(personaRows(undefined, personas)).toEqual([])
    expect(roleRows({ path: 'x', items: 0, workflow: [] }, roles)).toEqual([])
    expect(rightRows(undefined, rights)).toEqual([])
  })
})
