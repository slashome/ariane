import { Save } from 'lucide-react'
import { useState } from 'react'
import { featureKeys, featureLabels, featureOrigin, featureParents, isFeatureOn, useNodeChange } from '@/entities/node'
import type { FeatureKey, NodeSummary } from '@/shared/api'
import { cn, displayNode } from '@/shared/lib'
import { Badge, Button, Segmented } from '@/shared/ui'
import { choiceOf, featureChoices, featureValue, type FeatureChoice } from '../model/features'
import { inheritedSummary } from '../model/inherited'

const originStyles = {
  own: 'bg-primary/15 text-foreground',
  inherited: 'bg-muted text-muted-foreground',
  default: 'border-border text-muted-foreground',
} as const

const hints: Record<FeatureKey, string> = {
  epics: 'Large pieces of work that group stories',
  stories: 'User stories, between epics and tasks',
  'stories.roles': 'The roles stories are written for, with their rights; off by default',
  'stories.personas': 'Typical users, each holding a role; off by default',
  questions: 'Decisions put to someone',
  reflexions: 'Thoughts that may settle into decisions',
  ressources: 'External references and durable rules',
}

function DescriptionEditor({ node, saved }: { node: string; saved: string }) {
  const change = useNodeChange()
  const [draft, setDraft] = useState(saved)
  const changed = draft.trim() !== saved.trim()
  return (
    <section aria-labelledby="node-description" className="space-y-2">
      <h3 id="node-description" className="text-sm font-semibold">
        Description
      </h3>
      <p className="text-xs text-muted-foreground">
        What the node is, in Markdown: its role, its host repository, its stack, its sources of truth. Shown on its dashboard card; never inherited.
      </p>
      <textarea
        aria-label="Description"
        value={draft}
        rows={6}
        onChange={(event) => setDraft(event.target.value)}
        className="w-full max-w-3xl rounded-md border border-border bg-background p-2 font-mono text-sm focus-visible:outline-2 focus-visible:outline-ring"
      />
      <div className="flex gap-2">
        <Button size="sm" disabled={!changed || change.isPending} onClick={() => change.mutate({ node, description: draft.trim() === '' ? null : draft })}>
          <Save className="size-3.5" aria-hidden />
          Save the description
        </Button>
        {changed && (
          <Button size="sm" variant="ghost" onClick={() => setDraft(saved)}>
            Cancel
          </Button>
        )}
      </div>
    </section>
  )
}

function FeaturesTable({ summary }: { summary: NodeSummary }) {
  const change = useNodeChange()
  const node = summary.path
  const set = (key: FeatureKey, choice: FeatureChoice | null) => {
    if (choice === null || choice === choiceOf(summary, key)) {
      return
    }
    change.mutate({ node, features: { [key]: featureValue(choice) } })
  }
  return (
    <section aria-labelledby="node-features" className="space-y-2">
      <h3 id="node-features" className="text-sm font-semibold">
        Features
      </h3>
      <p className="text-xs text-muted-foreground">
        The kinds of items this node uses; tasks are always there. Each switch is inherited from the nearest node that sets it: on sets it here, off turns it off
        here and below, inherit takes the parent's value again.
      </p>
      <table aria-label="Features" className="w-full max-w-3xl text-sm">
        <thead>
          <tr className="text-left text-xs text-muted-foreground">
            <th className="py-1 font-medium">Feature</th>
            <th className="py-1 font-medium">Here</th>
            <th className="py-1 font-medium">Result</th>
            <th className="py-1 font-medium">From</th>
          </tr>
        </thead>
        <tbody>
          {featureKeys.map((key) => {
            const parent = featureParents[key]
            const depth = parent === undefined ? 0 : featureParents[parent] === undefined ? 1 : 2
            const origin = featureOrigin(node, summary.features_from?.[key])
            const on = isFeatureOn(summary.features, key)
            return (
              <tr key={key} className="border-t border-border">
                <th scope="row" className={cn('py-1.5 pr-3 text-left font-medium', depth === 1 && 'pl-5', depth === 2 && 'pl-10')}>
                  {featureLabels[key]}
                  <span className="block text-xs font-normal text-muted-foreground">{hints[key]}</span>
                </th>
                <td className="py-1.5 pr-3">
                  <Segmented label={featureLabels[key]} values={featureChoices} value={choiceOf(summary, key)} onChange={(choice) => set(key, choice)} />
                </td>
                <td className="py-1.5 pr-3" data-testid={`feature-${key}`}>
                  <span className={cn('text-xs font-medium', on ? 'text-foreground' : 'text-muted-foreground')}>{on ? 'on' : 'off'}</span>
                  {parent !== undefined && summary.features?.[key] && !isFeatureOn(summary.features, parent) && (
                    <span className="block text-xs text-muted-foreground">{featureLabels[parent]} are off</span>
                  )}
                </td>
                <td className="py-1.5 pr-3">
                  <Badge className={cn('border', originStyles[origin.kind])} data-testid={`feature-origin-${key}`}>
                    {origin.label}
                  </Badge>
                </td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </section>
  )
}

function Inherited({ summary }: { summary: NodeSummary }) {
  return (
    <section aria-labelledby="node-inherited" className="space-y-2">
      <h3 id="node-inherited" className="text-sm font-semibold">
        Inherited
      </h3>
      <dl className="grid max-w-3xl grid-cols-[10rem_1fr] gap-x-3 gap-y-1 text-sm">
        {inheritedSummary(summary).map((row) => (
          <div key={row.label} className="contents">
            <dt className="text-muted-foreground">{row.label}</dt>
            <dd data-testid={`inherited-${row.label.toLowerCase()}`}>{row.value}</dd>
          </div>
        ))}
      </dl>
    </section>
  )
}

export function GeneralTab({ summary }: { summary: NodeSummary }) {
  return (
    <div className="space-y-8">
      <DescriptionEditor key={`${summary.path}:${summary.description ?? ''}`} node={summary.path} saved={summary.description ?? ''} />
      <FeaturesTable summary={summary} />
      <Inherited summary={summary} />
      <p className="text-xs text-muted-foreground">Written in the own node.toml of {displayNode(summary.path)}, at once, never committed.</p>
    </div>
  )
}
