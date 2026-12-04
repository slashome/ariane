import { useParams } from 'react-router'
import { useQuestions } from '@/entities/question'
import { referenceFromSplat } from '@/shared/config'
import { ItemView } from '@/widgets/item-view'
import { QuestionAnswer } from './question-answer'

export function QuestionPage() {
  const { '*': splat } = useParams()
  const reference = referenceFromSplat(splat)
  const { data: questions = [] } = useQuestions()
  return (
    <div className="p-6">
      <ItemView reference={reference} sectionLabel="Questions">
        {(detail) => {
          const question = questions.find((entry) => entry.reference === detail.reference)
          return question ? <QuestionAnswer question={question} /> : null
        }}
      </ItemView>
    </div>
  )
}
