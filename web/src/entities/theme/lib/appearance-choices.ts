import { Monitor, Moon, Sun, Tv, type LucideIcon } from 'lucide-react'
import type { Appearance } from '../model/appearance'

const keywords = ['theme', 'dark mode', 'light mode']

export const appearanceChoices: Record<Appearance, { name: string; command: string; icon: LucideIcon; keywords: string[] }> = {
  system: { name: 'System', command: 'Appearance: follow the system', icon: Monitor, keywords },
  light: { name: 'Light', command: 'Appearance: light', icon: Sun, keywords },
  dark: { name: 'Dark', command: 'Appearance: dark', icon: Moon, keywords },
  crt: { name: 'CRT', command: 'Appearance: CRT', icon: Tv, keywords: [...keywords, 'crt', 'retro', 'terminal', 'phosphor'] },
}
