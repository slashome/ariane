import { useMemo } from 'react'
import { useLocation, useSearchParams } from 'react-router'
import { useItems } from '@/entities/item'
import { hasDescendants, NodePicker, useNodes } from '@/entities/node'
import { useItemFilters } from '@/features/filter-items'
import { routes, searchParamKeys } from '@/shared/config'
import { Switch } from '@/shared/ui'
import { nodeCounts } from '../model/node-counts'

export function NodeSwitcher() {
  const { data: everyNode = [] } = useNodes()
  const { pathname } = useLocation()
  const trackersOnly = pathname === routes.people
  const nodes = useMemo(
    () => (trackersOnly ? everyNode.filter((node) => node.tracker_from === node.path) : everyNode),
    [everyNode, trackersOnly],
  )
  const [params, setParams] = useSearchParams()
  const { data: items = [] } = useItems()
  const { filters, setIncludeDescendants } = useItemFilters()
  const { includeArchived, includeDescendants } = filters
  const counts = useMemo(
    () => nodeCounts(items, nodes.map((node) => node.path), { includeArchived, includeDescendants }),
    [items, nodes, includeArchived, includeDescendants],
  )
  const current = params.get(searchParamKeys.node)

  const select = (value: string | null) =>
    setParams(
      (previous) => {
        const next = new URLSearchParams(previous)
        if (value === null) {
          next.delete(searchParamKeys.node)
        } else {
          next.set(searchParamKeys.node, value)
        }
        return next
      },
      { replace: true },
    )

  return (
    <div className="flex items-center gap-3">
      <NodePicker
        label="Node"
        nodes={nodes}
        value={current}
        onChange={select}
        counts={counts}
        allLabel="All nodes"
        emptyMessage={trackersOnly ? 'No node binds a tracker' : 'No node'}
        className="w-72"
      />
      {hasDescendants(everyNode, current) && (
        <label className="flex items-center gap-2 text-sm whitespace-nowrap text-muted-foreground" title="Bring the items of the sub-nodes into every view">
          <Switch checked={filters.includeDescendants} onCheckedChange={setIncludeDescendants} aria-label="Include the sub-nodes" />
          Sub-nodes
        </label>
      )}
    </div>
  )
}
