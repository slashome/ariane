import { Network } from 'lucide-react'
import { useMemo } from 'react'
import { useSearchParams } from 'react-router'
import { isFeatureOn, sortNodes, useNodes } from '@/entities/node'
import { PersonasPanel } from '@/features/edit-personas'
import { useItemFilters } from '@/features/filter-items'
import type { NodeSummary } from '@/shared/api'
import { searchParamKeys } from '@/shared/config'
import { cn, displayNode } from '@/shared/lib'
import { EmptyState, ErrorState, LoadingState, NativeSelect, PageHeader } from '@/shared/ui'
import { nodeTomlPath } from '../model/estimates'
import { nodeTabs, tabOf, tabParam, type NodeTab } from '../model/node-tabs'
import { GeneralTab } from './general-tab'
import { ReleasesSection, SizesSection } from './node-sections'
import { ChangelogTab, FieldsTab, PeopleTab, RoutesTab, TrackerTab, WorkflowTab } from './node-tabs'

function TabContent({ tab, summary }: { tab: NodeTab; summary: NodeSummary }) {
  const node = summary.path
  switch (tab) {
    case 'general':
      return <GeneralTab summary={summary} />
    case 'sizes':
      return <SizesSection node={node} summary={summary} />
    case 'releases':
      return <ReleasesSection node={node} summary={summary} />
    case 'people':
      return <PeopleTab summary={summary} />
    case 'personas':
      return <PersonasPanel node={node} />
    case 'routes':
      return <RoutesTab summary={summary} />
    case 'workflow':
      return <WorkflowTab summary={summary} />
    case 'tracker':
      return <TrackerTab summary={summary} />
    case 'fields':
      return <FieldsTab summary={summary} />
    case 'changelog':
      return <ChangelogTab summary={summary} />
  }
}

export function NodeSettingsPage() {
  const [params, setParams] = useSearchParams()
  const { filters } = useItemFilters()
  const node = filters.node
  const { data: nodes, isPending, error } = useNodes()
  const sorted = useMemo(() => sortNodes(nodes ?? []), [nodes])
  const summary = node === null ? undefined : nodes?.find((entry) => entry.path === node)
  const personasOn = isFeatureOn(summary?.features, 'stories.personas')
  const shown = nodeTabs.filter((entry) => entry.value !== 'personas' || personasOn)
  const tab = tabOf(params.get(tabParam), personasOn)

  const update = (change: (next: URLSearchParams) => void) =>
    setParams(
      (current) => {
        const next = new URLSearchParams(current)
        change(next)
        return next
      },
      { replace: true },
    )
  const choose = (path: string) =>
    update((next) => {
      if (path === '') {
        next.delete(searchParamKeys.node)
      } else {
        next.set(searchParamKeys.node, path)
      }
    })
  const select = (value: NodeTab) =>
    update((next) => {
      if (value === nodeTabs[0].value) {
        next.delete(tabParam)
      } else {
        next.set(tabParam, value)
      }
    })

  return (
    <div className="flex flex-col gap-6 p-6">
      <PageHeader
        title="Node settings"
        description={
          node === null ? 'Choose the node to set: its description, its features and what it declares in its node.toml.' : `What ${displayNode(node)} declares and inherits`
        }
        actions={
          <NativeSelect aria-label="Node" value={node ?? ''} onChange={(event) => choose(event.target.value)} className="w-72 font-mono">
            <option value="">Choose a node…</option>
            {sorted.map((entry) => (
              <option key={entry.path} value={entry.path}>
                {displayNode(entry.path)}
              </option>
            ))}
          </NativeSelect>
        }
      >
        {node !== null && (
          <code className="mt-1 inline-block rounded bg-muted px-1.5 py-0.5 font-mono text-xs" data-testid="node-file">
            {nodeTomlPath(node)}
          </code>
        )}
      </PageHeader>
      {error ? (
        <ErrorState message={`Could not read the nodes: ${error.message}`} />
      ) : isPending ? (
        <LoadingState rows={3} />
      ) : node === null ? (
        <EmptyState icon={Network} title="No node chosen">
          Choose a node above, in the header, or with the gear of its card on the dashboard.
        </EmptyState>
      ) : summary === undefined ? (
        <ErrorState message={`${displayNode(node)} is not a node of the tree.`} />
      ) : (
        <>
          <div role="tablist" aria-label="Node settings" className="flex flex-wrap gap-1 border-b border-border">
            {shown.map((entry) => (
              <button
                key={entry.value}
                type="button"
                role="tab"
                aria-selected={tab === entry.value}
                onClick={() => select(entry.value)}
                className={cn(
                  '-mb-px border-b-2 border-transparent px-3 py-1.5 text-sm text-muted-foreground hover:text-foreground',
                  tab === entry.value && 'border-primary font-medium text-foreground',
                )}
              >
                {entry.label}
              </button>
            ))}
          </div>
          <div role="tabpanel" aria-label={nodeTabs.find((entry) => entry.value === tab)?.label}>
            <TabContent tab={tab} summary={summary} />
          </div>
        </>
      )}
    </div>
  )
}
