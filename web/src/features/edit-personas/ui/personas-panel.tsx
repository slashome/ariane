import { Pencil, Plus, Trash2, UserRound } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link, useLocation } from 'react-router'
import { useRemovePersona, usePersonas } from '../api/use-personas'
import { personaRows, type PersonaRow } from '../model/personas'
import { ItemReferences } from '@/entities/item'
import { featureOrigin, isFeatureOn, useNodeChange, useNodes } from '@/entities/node'
import { ApiError, type PersonaEntry } from '@/shared/api'
import { searchParamKeys } from '@/shared/config'
import { cn, displayNode } from '@/shared/lib'
import { Badge, Button, ConfirmDialog, DataTable, EmptyState, ErrorState, LoadingState, Markdown, type Column } from '@/shared/ui'
import { PersonaDialog } from './persona-dialog'

type Editing = { node: string; persona: PersonaEntry | null }

function entryOf(row: PersonaRow): PersonaEntry {
  return { id: row.id, name: row.name, description: row.description, used_by: row.used_by }
}

function PersonaName({ row }: { row: PersonaRow }) {
  return (
    <div className="min-w-48">
      <span className="font-medium">{row.name}</span>
      {row.description && <Markdown source={row.description} className="markdown-compact mt-0.5" />}
    </div>
  )
}

const originStyles = {
  own: 'bg-primary/15 text-foreground',
  inherited: 'bg-muted text-muted-foreground',
  default: 'border-border text-muted-foreground',
} as const

function NodeLink({ node }: { node: string }) {
  const { pathname, search } = useLocation()
  const params = new URLSearchParams(search)
  params.set(searchParamKeys.node, node)
  return (
    <Link to={{ pathname, search: `?${params.toString()}` }} className="font-medium text-foreground underline underline-offset-2 hover:text-primary">
      {displayNode(node)}
    </Link>
  )
}

function TurnOn({ node, from }: { node: string; from: string | null }) {
  const change = useNodeChange()
  return (
    <EmptyState icon={UserRound} title={`Personas are off in ${displayNode(node)}`}>
      <p>
        {from === null ? 'They are off unless a node turns them on.' : from === node ? 'This node turns them off.' : `Turned off by ${displayNode(from)}.`} Stories are
        written for personas only where the feature <code>stories.personas</code> is on.
      </p>
      <Button
        size="sm"
        variant="outline"
        className="mt-2"
        disabled={change.isPending}
        onClick={() => change.mutate({ node, features: { 'stories.personas': true } })}
      >
        Turn personas on here
      </Button>
    </EmptyState>
  )
}

export function PersonasPanel({ node }: { node: string | null }) {
  const personas = usePersonas()
  const { data: nodes, isPending: nodesPending } = useNodes()
  const remove = useRemovePersona()
  const [editing, setEditing] = useState<Editing | null>(null)
  const [removing, setRemoving] = useState<{ node: string; persona: PersonaEntry } | null>(null)
  const [blocked, setBlocked] = useState<string[] | null>(null)
  const summary = node === null ? undefined : nodes?.find((entry) => entry.path === node)
  const rows = useMemo(() => personaRows(summary, personas.data ?? []), [summary, personas.data])
  const enabledDirectories = useMemo(
    () =>
      (personas.data ?? []).filter((directory) =>
        isFeatureOn(nodes?.find((entry) => entry.path === directory.node)?.features, 'stories.personas'),
      ),
    [personas.data, nodes],
  )

  const confirmRemove = () => {
    if (removing === null) {
      return
    }
    remove.mutate(
      { node: removing.node, id: removing.persona.id },
      {
        onSettled: () => setRemoving(null),
        onError: (failure) => {
          if (failure instanceof ApiError && failure.status === 409) {
            const items = (failure.body as { items?: string[] } | null)?.items ?? []
            setBlocked(items)
          }
        },
      },
    )
  }

  const actions = (row: PersonaRow) =>
    row.own ? (
      <div className="flex justify-end gap-1">
        <button
          type="button"
          className="icon-button size-7"
          aria-label={`Edit ${row.name}`}
          onClick={() => setEditing({ node: row.from, persona: entryOf(row) })}
        >
          <Pencil className="size-3.5" aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button size-7 hover:text-red-600"
          aria-label={`Remove ${row.name}`}
          onClick={() => setRemoving({ node: row.from, persona: entryOf(row) })}
        >
          <Trash2 className="size-3.5" aria-hidden />
        </button>
      </div>
    ) : (
      <span className="block text-right text-xs text-muted-foreground">
        Edit in <NodeLink node={row.from} />
      </span>
    )

  const columns = (current: string): Column<PersonaRow>[] => [
    { id: 'name', header: 'Name', sortValue: (row) => row.name, cell: (row) => <PersonaName row={row} /> },
    { id: 'id', header: 'Id', sortValue: (row) => row.id, className: 'font-mono text-xs', cell: (row) => row.id },
    {
      id: 'from',
      header: 'From',
      sortValue: (row) => (row.own ? '' : row.from),
      cell: (row) => {
        const origin = featureOrigin(current, row.from)
        return (
          <Badge className={cn('border', originStyles[origin.kind])} data-testid={`persona-origin-${row.id}`}>
            {origin.label}
          </Badge>
        )
      },
    },
    { id: 'stories', header: 'Stories', sortValue: (row) => row.used_by.length || null, cell: (row) => <ItemReferences references={row.used_by} /> },
    { id: 'actions', header: '', headerClassName: 'w-28', cell: actions },
  ]

  const directoryRows = (directory: { node: string; personas: PersonaEntry[] }): PersonaRow[] =>
    directory.personas.map((persona) => ({ ...persona, from: directory.node, own: true }))

  let content
  if (personas.error) {
    content = <ErrorState message={`Could not read the personas: ${personas.error.message}`} />
  } else if (personas.isPending || nodesPending) {
    content = <LoadingState rows={3} />
  } else if (node === null) {
    content =
      enabledDirectories.length === 0 ? (
        <EmptyState icon={UserRound} title="No persona declared">
          Choose a node in the header to add its first persona, once the feature <code>stories.personas</code> is on there.
        </EmptyState>
      ) : (
        enabledDirectories.map((directory) => (
          <section key={directory.node} className="space-y-2">
            <h2 className="text-sm font-semibold">
              <span className="font-mono">{displayNode(directory.node)}</span>
            </h2>
            <DataTable
              rows={directoryRows(directory)}
              columns={columns(directory.node)}
              rowKey={(row) => row.id}
              storageKey="personas"
              label={`Personas of ${displayNode(directory.node)}`}
            />
          </section>
        ))
      )
  } else if (summary === undefined) {
    content = <p className="text-sm text-muted-foreground">{displayNode(node)} is not a node of the tree.</p>
  } else if (!isFeatureOn(summary.features, 'stories.personas')) {
    const deciding = isFeatureOn(summary.features, 'stories') ? 'stories.personas' : 'stories'
    content = <TurnOn node={node} from={summary.features_from?.[deciding] ?? null} />
  } else {
    content = (
      <section className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-xs text-muted-foreground">
            The personas the stories of {displayNode(node)} may be written for: its own, and those it inherits.
          </p>
          <Button size="sm" variant="outline" onClick={() => setEditing({ node, persona: null })}>
            <Plus className="size-3.5" aria-hidden />
            Add a persona
          </Button>
        </div>
        {rows.length === 0 ? (
          <p className="rounded-lg border border-dashed border-border p-4 text-sm text-muted-foreground">No persona yet.</p>
        ) : (
          <DataTable rows={rows} columns={columns(node)} rowKey={(row) => row.id} storageKey="personas" label={`Personas of ${displayNode(node)}`} />
        )}
      </section>
    )
  }

  return (
    <>
      {content}
      {editing && (
        <PersonaDialog
          key={`${editing.node}:${editing.persona?.id ?? 'new'}`}
          node={editing.node}
          persona={editing.persona}
          onClose={() => setEditing(null)}
        />
      )}
      <ConfirmDialog
        open={removing !== null}
        onOpenChange={(open) => !open && setRemoving(null)}
        title={`Remove ${removing?.persona.name ?? ''}?`}
        description="It leaves the personas of this node. Refused while stories are still written for it."
        confirmLabel={remove.isPending ? 'Removing…' : 'Remove'}
        pending={remove.isPending}
        onConfirm={confirmRemove}
      />
      <ConfirmDialog
        open={blocked !== null}
        onOpenChange={(open) => !open && setBlocked(null)}
        title="Still in use"
        description={`These stories are written for this persona: ${(blocked ?? []).join(', ')}. Take it out of their personas first.`}
        confirmLabel="OK"
        onConfirm={() => setBlocked(null)}
      />
    </>
  )
}
