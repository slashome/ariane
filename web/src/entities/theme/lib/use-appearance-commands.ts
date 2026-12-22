import { Monitor, Moon, Sun, Tv, type LucideIcon } from 'lucide-react'
import type { Command } from '@/shared/lib'
import { appearances, setAppearance, useAppearance, type Appearance } from '../model/appearance'

const keywords = ['theme', 'dark mode', 'light mode']

const labels: Record<Appearance, { title: string; icon: LucideIcon; keywords: string[] }> = {
  system: { title: 'Appearance: follow the system', icon: Monitor, keywords },
  light: { title: 'Appearance: light', icon: Sun, keywords },
  dark: { title: 'Appearance: dark', icon: Moon, keywords },
  crt: { title: 'Appearance: CRT', icon: Tv, keywords: [...keywords, 'crt', 'retro', 'terminal', 'phosphor'] },
}

export function useAppearanceCommands(): Command[] {
  const current = useAppearance()
  return appearances.map((appearance) => ({
    id: `appearance:${appearance}`,
    group: 'Actions',
    title: labels[appearance].title,
    icon: labels[appearance].icon,
    keywords: labels[appearance].keywords,
    hint: appearance === current ? 'current' : undefined,
    run: () => setAppearance(appearance),
  }))
}
