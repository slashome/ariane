import { givenFrom, parseTaskTitles, type AnswerDraft } from './answer-form'

const base: AnswerDraft = { hasOptions: true, choice: null, addingOther: false, otherId: '', otherLabel: '', text: '' }

describe('givenFrom', () => {
  it('names an existing option once chosen', () => {
    expect(givenFrom({ ...base, choice: 'uuid' })).toEqual({ kind: 'option', id: 'uuid' })
    expect(givenFrom(base)).toBeNull()
  })

  it('names a new option only once both its id and its label are filled', () => {
    expect(givenFrom({ ...base, addingOther: true, otherId: 'redis', otherLabel: 'Redis' })).toEqual({
      kind: 'other',
      id: 'redis',
      label: 'Redis',
    })
    expect(givenFrom({ ...base, addingOther: true, otherId: 'redis', otherLabel: '' })).toBeNull()
    expect(givenFrom({ ...base, addingOther: true, otherId: '', otherLabel: 'Redis' })).toBeNull()
  })

  it('takes free text only for a question without options', () => {
    expect(givenFrom({ ...base, hasOptions: false, text: '  Yes, in French.  ' })).toEqual({
      kind: 'text',
      text: 'Yes, in French.',
    })
    expect(givenFrom({ ...base, hasOptions: false, text: '   ' })).toBeNull()
  })
})

describe('parseTaskTitles', () => {
  it('keeps one title per non-blank line, trimmed', () => {
    expect(parseTaskTitles('Implement it\n\n  Write a test  \n')).toEqual(['Implement it', 'Write a test'])
    expect(parseTaskTitles('')).toEqual([])
    expect(parseTaskTitles('   \n  ')).toEqual([])
  })
})
