import { useEffect } from 'react'
import { applyFavicon, applyTheme, crtPhosphor, defaultColor, useAppearance, useSettings, useThemePreview } from '@/entities/theme'

export function ThemeSync() {
  const { data: settings } = useSettings()
  const preview = useThemePreview()
  const appearance = useAppearance()
  const primary = preview?.primary ?? settings?.theme.primary ?? defaultColor
  const secondary = preview?.secondary ?? settings?.theme.secondary ?? defaultColor
  const favicon = appearance === 'crt' ? crtPhosphor : primary
  useEffect(() => applyTheme({ primary, secondary }), [primary, secondary])
  useEffect(() => applyFavicon(favicon), [favicon])
  return null
}
