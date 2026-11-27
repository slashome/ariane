import type { QuestionGiven } from '@/shared/api'

export interface AnswerDraft {
  hasOptions: boolean
  choice: string | null
  addingOther: boolean
  otherId: string
  otherLabel: string
  text: string
}

// One task title per line, blank lines dropped (T156, "Tâches à créer").
export function parseTaskTitles(raw: string): string[] {
  return raw
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '')
}

// The answer a draft gives, `null` while it names none yet: an existing option, a new one added
// through "Other", or free text for a question without options.
export function givenFrom(draft: AnswerDraft): QuestionGiven | null {
  if (!draft.hasOptions) {
    const text = draft.text.trim()
    return text === '' ? null : { kind: 'text', text }
  }
  if (draft.addingOther) {
    const id = draft.otherId.trim()
    const label = draft.otherLabel.trim()
    return id === '' || label === '' ? null : { kind: 'other', id, label }
  }
  return draft.choice === null ? null : { kind: 'option', id: draft.choice }
}
