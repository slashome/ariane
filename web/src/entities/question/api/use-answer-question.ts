import { useMutation, useQueryClient } from '@tanstack/react-query'
import { answerQuestion, queryKeys, type Question, type QuestionAnswerRequest } from '@/shared/api'
import { toast } from '@/shared/ui'

// Answers, or drops, a question through the same code `ariane answer` runs (ADR-0031). Merges the
// updated question into the cached list and refreshes the items the created tasks and the answer
// may have changed.
export function useAnswerQuestion() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (request: QuestionAnswerRequest) => answerQuestion(request),
    onSuccess: ({ question, created }) => {
      queryClient.setQueryData<Question[]>(queryKeys.questions, (questions) =>
        questions?.map((entry) => (entry.path === question.path ? question : entry)),
      )
      void queryClient.invalidateQueries({ queryKey: queryKeys.items })
      void queryClient.invalidateQueries({ queryKey: queryKeys.itemDetails })
      void queryClient.invalidateQueries({ queryKey: queryKeys.repo })
      const plural = created.length === 1 ? 'task' : 'tasks'
      toast.success(
        question.status === 'dropped'
          ? 'Question dropped'
          : created.length === 0
            ? 'Question answered'
            : `Question answered, ${created.length} ${plural} created`,
      )
    },
    onError: (error: Error) => {
      toast.error(`Could not answer: ${error.message}`)
    },
  })
}
