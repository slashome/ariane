import { useEffect } from 'react'
import { applyAppearance, resolveAppearance, systemDark, useAppearance } from '@/entities/theme'

export function AppearanceSync() {
  const appearance = useAppearance()
  useEffect(() => {
    const apply = () => applyAppearance(resolveAppearance(appearance, systemDark.matches()))
    apply()
    return appearance === 'system' ? systemDark.subscribe(apply) : undefined
  }, [appearance])
  return null
}
