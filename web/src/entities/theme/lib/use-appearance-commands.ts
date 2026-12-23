import type { Command } from '@/shared/lib'
import { appearances, setAppearance, useAppearance } from '../model/appearance'
import { appearanceChoices } from './appearance-choices'

export function useAppearanceCommands(): Command[] {
  const current = useAppearance()
  return appearances.map((appearance) => ({
    id: `appearance:${appearance}`,
    group: 'Actions',
    title: appearanceChoices[appearance].command,
    icon: appearanceChoices[appearance].icon,
    keywords: appearanceChoices[appearance].keywords,
    hint: appearance === current ? 'current' : undefined,
    run: () => setAppearance(appearance),
  }))
}
