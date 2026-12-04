import { makeQuestion } from '@/shared/api'
import { answerLabel, optionOf, recommendedOption } from './options'

const question = makeQuestion({
  options: [
    { id: 'uuid', label: 'UUID v7', summary: 'Sortable' },
    { id: 'hash', label: 'Content hash', summary: null },
  ],
  recommended: 'uuid',
})

describe('optionOf', () => {
  it('finds the option by id, null for none or an unknown one', () => {
    expect(optionOf(question, 'hash')?.label).toBe('Content hash')
    expect(optionOf(question, null)).toBeNull()
    expect(optionOf(question, 'nope')).toBeNull()
  })
})

describe('recommendedOption', () => {
  it('reads the recommended option', () => {
    expect(recommendedOption(question)?.id).toBe('uuid')
    expect(recommendedOption(makeQuestion({ recommended: null }))).toBeNull()
  })
})

describe('answerLabel', () => {
  it("shows an option's label, or the free text itself without options", () => {
    expect(answerLabel({ ...question, answer: 'hash' })).toBe('Content hash')
    expect(answerLabel(makeQuestion({ options: [], answer: 'Yes, in French.' }))).toBe('Yes, in French.')
    expect(answerLabel(makeQuestion({ answer: null }))).toBeNull()
  })
})
