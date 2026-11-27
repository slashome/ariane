import { useQuery } from '@tanstack/react-query'
import { fetchQuestions, queryKeys } from '@/shared/api'

export function useQuestions() {
  return useQuery({ queryKey: queryKeys.questions, queryFn: fetchQuestions })
}
