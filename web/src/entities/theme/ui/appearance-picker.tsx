import { cn } from '@/shared/lib'
import { appearanceChoices } from '../lib/appearance-choices'
import { appearances, setAppearance, useAppearance } from '../model/appearance'

export function AppearancePicker() {
  const current = useAppearance()
  return (
    <div role="group" aria-label="Appearance" className="grid max-w-xl grid-cols-2 gap-2 sm:grid-cols-4">
      {appearances.map((appearance) => {
        const { name, icon: Icon } = appearanceChoices[appearance]
        const chosen = appearance === current
        return (
          <button
            key={appearance}
            type="button"
            aria-pressed={chosen}
            onClick={() => setAppearance(appearance)}
            className={cn(
              'flex flex-col items-center gap-1.5 rounded-lg border border-border px-3 py-3 text-sm hover:bg-muted focus-visible:outline-2 focus-visible:outline-ring',
              chosen && 'border-primary bg-primary/10 font-medium hover:bg-primary/10',
            )}
          >
            <Icon className="size-5" aria-hidden />
            {name}
          </button>
        )
      })}
    </div>
  )
}
