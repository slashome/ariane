import { Eye, Palette, Pin, RotateCcw, Save, TriangleAlert } from 'lucide-react'
import { useEffect, useState } from 'react'
import { AppearancePicker, defaultColor, previewTheme, readableOnLightBackground, useAppearance, useSaveTheme, useSettings } from '@/entities/theme'
import type { Theme } from '@/shared/api'
import { cn } from '@/shared/lib'
import { Brand, Button, ErrorState, LoadingState, PageHeader } from '@/shared/ui'
import { matchingPreset, presets, sameTheme } from '../model/presets'
import { ColorField } from './color-field'

const custom = 'Custom'

const option = 'flex items-center gap-2 rounded-full border border-border py-1 pr-3 pl-1 text-xs hover:bg-muted'

function Swatches({ theme }: { theme: Theme }) {
  return (
    <span className="flex" aria-hidden>
      <span className="size-4 rounded-full" style={{ background: theme.primary }} />
      <span className="-ml-1 size-4 rounded-full ring-2 ring-background" style={{ background: theme.secondary }} />
    </span>
  )
}

function Preview() {
  return (
    <div className="space-y-3 rounded-lg border border-border p-4" aria-label="Preview">
      <div className="flex items-center gap-2 font-semibold">
        <Brand />
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <Button size="sm">Primary button</Button>
        <a href="#preview" onClick={(event) => event.preventDefault()} className="text-sm text-primary hover:underline">
          A link
        </a>
        <button type="button" className="icon-button size-6" aria-label="An icon button">
          <Eye className="size-3.5" aria-hidden />
        </button>
      </div>
      <div className="w-56 space-y-0.5">
        <div className="flex items-center gap-2.5 rounded-md bg-accent/15 py-1.5 pl-3 text-sm font-medium shadow-[inset_2px_0_0_var(--color-accent)]">
          <Pin className="size-4" aria-hidden />
          Active menu entry
        </div>
        <div className="flex items-center gap-2.5 rounded-md py-1.5 pl-3 text-sm text-muted-foreground">
          <Pin className="size-4" aria-hidden />
          Another entry
        </div>
      </div>
    </div>
  )
}

function ThemeSection() {
  const { data: settings, isPending, error } = useSettings()
  const save = useSaveTheme()
  const crt = useAppearance() === 'crt'
  const [draft, setDraft] = useState<Theme | null>(null)
  const [customChosen, setCustomChosen] = useState(false)
  const saved = settings?.theme
  const theme = draft ?? saved ?? { primary: defaultColor, secondary: defaultColor }
  const changed = draft !== null && !sameTheme(draft, saved)
  const choice = customChosen ? custom : (matchingPreset(theme) ?? custom)

  useEffect(() => {
    previewTheme(changed ? draft : null)
  }, [draft, changed])
  useEffect(() => () => previewTheme(null), [])

  const update = (next: Partial<Theme>) => setDraft({ ...theme, ...next })
  const choose = (next: Theme | null) => {
    setCustomChosen(false)
    setDraft(next)
  }

  if (error) {
    return <ErrorState message={`Could not read the settings: ${error.message}`} />
  }
  if (isPending) {
    return <LoadingState rows={3} />
  }
  return (
    <section aria-labelledby="theme-title" className="grid max-w-4xl gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
      <div className="space-y-4">
        <div className="space-y-1">
          <h2 id="theme-title" className="text-sm font-semibold">
            Theme
          </h2>
          <p className="text-xs text-muted-foreground">
            Saved in settings.toml at the root of the content repository, versioned with the content: commit it to keep the theme on every machine.
          </p>
        </div>
        {crt && (
          <p id="theme-crt" className="rounded-md border border-border bg-muted px-3 py-2 text-xs">
            The CRT appearance draws everything in amber, whatever the theme. Pick another appearance to see or change the theme.
          </p>
        )}
        <fieldset disabled={crt} aria-describedby={crt ? 'theme-crt' : undefined} className={cn('min-w-0 space-y-5', crt && 'opacity-50')}>
          <div role="group" aria-label="Theme" className="flex flex-wrap gap-2">
            {presets.map((preset) => (
              <button
                key={preset.name}
                type="button"
                aria-pressed={choice === preset.name}
                onClick={() => choose(preset.theme)}
                className={cn(option, choice === preset.name && 'border-primary bg-primary/10')}
              >
                <Swatches theme={preset.theme} />
                {preset.name}
              </button>
            ))}
            <button
              type="button"
              aria-pressed={choice === custom}
              onClick={() => setCustomChosen(true)}
              className={cn(option, 'pl-2', choice === custom && 'border-primary bg-primary/10')}
            >
              <Palette className="size-3.5" aria-hidden />
              {custom}
            </button>
          </div>
          {choice === custom && (
            <div className="space-y-5">
              <ColorField
                id="primary"
                label="Primary"
                hint="Buttons, links, focus rings, the logo and the favicon."
                value={theme.primary}
                onChange={(primary) => update({ primary })}
              />
              {!readableOnLightBackground(theme.primary) && (
                <p className="flex items-start gap-1.5 text-xs text-amber-700 dark:text-amber-300">
                  <TriangleAlert className="mt-px size-3.5 shrink-0" aria-hidden />
                  Too light to stand out from the light background (contrast under 3:1): links and focus rings will be hard to see.
                </p>
              )}
              <ColorField
                id="secondary"
                label="Secondary"
                hint="The accent: the active menu entry and the halo behind icon buttons."
                value={theme.secondary}
                onChange={(secondary) => update({ secondary })}
              />
            </div>
          )}
          <div className="flex flex-wrap gap-2 pt-1">
            <Button disabled={!changed || save.isPending} onClick={() => draft && save.mutate(draft, { onSuccess: () => choose(null) })}>
              <Save className="size-4" aria-hidden />
              {save.isPending ? 'Saving…' : 'Save'}
            </Button>
            <Button variant="ghost" disabled={!changed} onClick={() => choose(null)}>
              Cancel
            </Button>
            <Button variant="outline" className="ml-auto" onClick={() => choose({ primary: defaultColor, secondary: defaultColor })}>
              <RotateCcw className="size-4" aria-hidden />
              Default
            </Button>
          </div>
          {changed && <p className="text-xs text-muted-foreground">Previewing across the interface — not saved yet.</p>}
        </fieldset>
      </div>
      <Preview />
    </section>
  )
}

export function DisplaySettingsPage() {
  return (
    <div className="flex flex-col gap-8 p-6">
      <PageHeader
        title="Display"
        description="The appearance is chosen per browser; the theme is saved with the content, in settings.toml."
      />
      <section aria-labelledby="appearance-title" className="space-y-3">
        <div className="space-y-1">
          <h2 id="appearance-title" className="text-sm font-semibold">
            Appearance
          </h2>
          <p className="text-xs text-muted-foreground">
            Kept in this browser's local storage, not in settings.toml: each machine keeps its own. Applied at once, like the appearance commands of the command palette.
          </p>
        </div>
        <AppearancePicker />
      </section>
      <ThemeSection />
    </div>
  )
}
