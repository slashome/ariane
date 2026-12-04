import { useCallback } from 'react'
import { useSearchParams } from 'react-router'

export function useSearchParam(key: string): [string | null, (value: string | null) => void] {
  const [params, setParams] = useSearchParams()
  const set = useCallback(
    (value: string | null) =>
      setParams((current) => {
        const next = new URLSearchParams(current)
        if (value === null) {
          next.delete(key)
        } else {
          next.set(key, value)
        }
        return next
      }),
    [key, setParams],
  )
  return [params.get(key), set]
}
