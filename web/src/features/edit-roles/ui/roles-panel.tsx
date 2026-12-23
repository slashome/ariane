import { KeyRound, Pencil, Plus, Trash2, UserRound } from 'lucide-react'
import { useMemo, useState, type ReactNode } from 'react'
import { Link, useLocation } from 'react-router'
import { usePersonas, useRemovePersona, useRemoveRight, useRemoveRole, useRights, useRoles } from '../api/use-vocabulary'
import {
  labelsOf,
  personaRows,
  rightRows,
  roleRows,
  type PersonaRow,
  type RightRow,
  type RoleRow,
  type VocabularyKind,
  type VocabularyRow,
} from '../model/vocabulary'
import { ItemReferences } from '@/entities/item'
import { decidingOff, featureOrigin, isFeatureOn, useNodeChange, useNodes } from '@/entities/node'
import { ApiError, type NodeSummary } from '@/shared/api'
import { searchParamKeys } from '@/shared/config'
import { cn, displayNode } from '@/shared/lib'
import { Badge, Button, Clamped, ConfirmDialog, DataTable, EmptyState, ErrorState, LoadingState, Markdown, type Column } from '@/shared/ui'
import { EntryDialog, type EditedEntry, type EntryOption } from './entry-dialog'

type Editing = { kind: VocabularyKind; node: string; entry: EditedEntry | null }
type Removing = { kind: VocabularyKind; node: string; id: string; name: string }

const originStyles = {
  own: 'bg-primary/15 text-foreground',
  inherited: 'bg-muted text-muted-foreground',
  default: 'border-border text-muted-foreground',
} as const

const counted = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`

function editedRole(row: RoleRow): EditedEntry {
  return {
    id: row.id,
    name: row.name,
    description: row.description,
    rights: row.rights,
    renames: `the ${counted(row.used_by.length, 'story', 'stories')} naming it and the ${counted(row.personas.length, 'persona', 'personas')} holding it`,
  }
}

function editedPersona(row: PersonaRow): EditedEntry {
  return {
    id: row.id,
    name: row.name,
    description: row.description,
    role: row.role,
    renames: `the ${counted(row.used_by.length, 'story', 'stories')} written for it`,
  }
}

function editedRight(row: RightRow): EditedEntry {
  return { id: row.id, name: row.name, description: row.description, renames: `the ${counted(row.roles.length, 'role', 'roles')} holding it` }
}

function optionsOf(declared: Record<string, { name: string }> | undefined): EntryOption[] {
  return Object.entries(declared ?? {})
    .map(([id, entry]) => ({ id, name: entry.name }))
    .sort((left, right) => left.name.localeCompare(right.name))
}

function NameCell({ row }: { row: VocabularyRow }) {
  return (
    <div className="min-w-48">
      <span className="font-medium">{row.name}</span>
      {row.description && (
        <Clamped className="mt-0.5">
          <Markdown source={row.description} className="markdown-compact" />
        </Clamped>
      )}
    </div>
  )
}

function Chips({ labels }: { labels: string[] }) {
  if (labels.length === 0) {
    return <span className="text-xs text-muted-foreground">—</span>
  }
  return (
    <ul className="flex flex-wrap gap-1">
      {labels.map((label) => (
        <li key={label} className="rounded-full border border-border px-2 py-0.5 text-xs">
          {label}
        </li>
      ))}
    </ul>
  )
}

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

const turnOnTexts: Record<'stories.roles' | 'stories.personas', { noun: string; text: string }> = {
  'stories.roles': { noun: 'Roles', text: 'Stories name roles, and roles hold rights, only where the feature stories.roles is on.' },
  'stories.personas': { noun: 'Personas', text: 'Stories are written for personas only where the feature stories.personas is on, under stories.roles.' },
}

function TurnOn({ summary, feature }: { summary: NodeSummary; feature: 'stories.roles' | 'stories.personas' }) {
  const change = useNodeChange()
  const node = summary.path
  const from = summary.features_from?.[decidingOff(summary.features, feature)] ?? null
  const { noun, text } = turnOnTexts[feature]
  return (
    <EmptyState icon={feature === 'stories.roles' ? KeyRound : UserRound} title={`${noun} are off in ${displayNode(node)}`}>
      <p>
        {from === null ? 'They are off unless a node turns them on.' : from === node ? 'This node turns them off.' : `Turned off by ${displayNode(from)}.`} {text}
      </p>
      <Button
        size="sm"
        variant="outline"
        className="mt-2"
        disabled={change.isPending}
        onClick={() => change.mutate({ node, features: { [feature]: true } })}
      >
        Turn {noun.toLowerCase()} on here
      </Button>
    </EmptyState>
  )
}

function Section({ title, hint, onAdd, addLabel, children }: { title: string; hint?: string; onAdd?: () => void; addLabel: string; children: ReactNode }) {
  return (
    <section className="space-y-2" aria-label={title}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold">{title}</h3>
          {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
        </div>
        {onAdd && (
          <Button size="sm" variant="outline" onClick={onAdd}>
            <Plus className="size-3.5" aria-hidden />
            {addLabel}
          </Button>
        )}
      </div>
      {children}
    </section>
  )
}

function VocabularyTable<R extends VocabularyRow>({
  kind,
  current,
  rows,
  extra,
  label,
  onEdit,
  onRemove,
}: {
  kind: VocabularyKind
  current: string
  rows: R[]
  extra: Column<R>[]
  label: string
  onEdit: (row: R) => void
  onRemove: (row: R) => void
}) {
  if (rows.length === 0) {
    return <p className="rounded-lg border border-dashed border-border p-4 text-sm text-muted-foreground">No {kind} yet.</p>
  }
  const columns: Column<R>[] = [
    { id: 'name', header: 'Name', sortValue: (row) => row.name, cell: (row) => <NameCell row={row} /> },
    { id: 'id', header: 'Id', sortValue: (row) => row.id, className: 'font-mono text-xs', cell: (row) => row.id },
    ...extra,
    {
      id: 'from',
      header: 'From',
      sortValue: (row) => (row.own ? '' : row.from),
      cell: (row) => {
        const origin = featureOrigin(current, row.from)
        return (
          <Badge className={cn('border', originStyles[origin.kind])} data-testid={`${kind}-origin-${row.id}`}>
            {origin.label}
          </Badge>
        )
      },
    },
    {
      id: 'actions',
      header: '',
      headerClassName: 'w-28',
      cell: (row) =>
        row.own ? (
          <div className="flex justify-end gap-1">
            <button type="button" className="icon-button size-7" aria-label={`Edit ${row.name}`} onClick={() => onEdit(row)}>
              <Pencil className="size-3.5" aria-hidden />
            </button>
            <button type="button" className="icon-button size-7 hover:text-red-600" aria-label={`Remove ${row.name}`} onClick={() => onRemove(row)}>
              <Trash2 className="size-3.5" aria-hidden />
            </button>
          </div>
        ) : (
          <span className="block text-right text-xs text-muted-foreground">
            Edit in <NodeLink node={row.from} />
          </span>
        ),
    },
  ]
  return <DataTable rows={rows} columns={columns} rowKey={(row) => row.id} storageKey={`${kind}s`} label={label} />
}

function ownOnly(summary: NodeSummary | undefined, node: string): NodeSummary | undefined {
  if (summary === undefined) {
    return undefined
  }
  const own = <T,>(declared: Record<string, T> | undefined, sources: Record<string, string> | undefined) =>
    Object.fromEntries(Object.entries(declared ?? {}).filter(([id]) => (sources?.[id] ?? node) === node))
  return {
    ...summary,
    roles: own(summary.roles, summary.roles_from),
    rights: own(summary.rights, summary.rights_from),
    personas: own(summary.personas, summary.personas_from),
  }
}

export function RolesPanel({ node }: { node: string | null }) {
  const roles = useRoles()
  const rights = useRights()
  const personas = usePersonas()
  const { data: nodes, isPending: nodesPending } = useNodes()
  const removeRole = useRemoveRole()
  const removePersona = useRemovePersona()
  const removeRight = useRemoveRight()
  const [editing, setEditing] = useState<Editing | null>(null)
  const [removing, setRemoving] = useState<Removing | null>(null)
  const [blocked, setBlocked] = useState<string[] | null>(null)
  const summaryOf = (path: string) => nodes?.find((entry) => entry.path === path)
  const summary = node === null ? undefined : summaryOf(node)
  const enabledNodes = useMemo(
    () => (roles.data ?? []).map((directory) => directory.node).filter((path) => isFeatureOn(nodes?.find((entry) => entry.path === path)?.features, 'stories.roles')),
    [roles.data, nodes],
  )
  const remove = { role: removeRole, persona: removePersona, right: removeRight }

  const confirmRemove = () => {
    if (removing === null) {
      return
    }
    remove[removing.kind].mutate(
      { node: removing.node, id: removing.id },
      {
        onSettled: () => setRemoving(null),
        onError: (failure) => {
          if (failure instanceof ApiError && failure.status === 409) {
            setBlocked((failure.body as { items?: string[] } | null)?.items ?? [])
          }
        },
      },
    )
  }

  const removal = (kind: VocabularyKind) => (row: VocabularyRow) => setRemoving({ kind, node: row.from, id: row.id, name: row.name })

  const sections = (current: NodeSummary, adding: boolean) => {
    const path = current.path
    const shown = adding ? current : ownOnly(current, path)
    const personasOn = isFeatureOn(current.features, 'stories.personas')
    const roleColumns: Column<RoleRow>[] = [
      { id: 'rights', header: 'Rights', cell: (row) => <Chips labels={labelsOf(current.rights, row.rights)} /> },
      { id: 'personas', header: 'Personas', cell: (row) => <Chips labels={row.personas} /> },
      { id: 'stories', header: 'Stories', sortValue: (row) => row.used_by.length || null, cell: (row) => <ItemReferences references={row.used_by} relativeTo={path} /> },
    ]
    const personaColumns: Column<PersonaRow>[] = [
      {
        id: 'role',
        header: 'Role',
        sortValue: (row) => row.role,
        cell: (row) => (row.role === null ? <span className="text-xs text-red-600">no role</span> : <Chips labels={labelsOf(current.roles, [row.role])} />),
      },
      { id: 'stories', header: 'Stories', sortValue: (row) => row.used_by.length || null, cell: (row) => <ItemReferences references={row.used_by} relativeTo={path} /> },
    ]
    const rightColumns: Column<RightRow>[] = [{ id: 'roles', header: 'Roles', cell: (row) => <Chips labels={row.roles} /> }]
    const add = (kind: VocabularyKind) => (adding ? () => setEditing({ kind, node: path, entry: null }) : undefined)
    return (
      <>
        <Section
          title="Roles"
          hint={adding ? `The roles the stories of ${displayNode(path)} name, each holding rights: its own, and those it inherits.` : undefined}
          onAdd={add('role')}
          addLabel="Add a role"
        >
          <VocabularyTable
            kind="role"
            current={path}
            rows={roleRows(shown, roles.data ?? [])}
            extra={roleColumns}
            label={`Roles of ${displayNode(path)}`}
            onEdit={(row) => setEditing({ kind: 'role', node: row.from, entry: editedRole(row) })}
            onRemove={removal('role')}
          />
        </Section>
        {personasOn ? (
          <Section
            title="Personas"
            hint={adding ? `The typical users the stories of ${displayNode(path)} are written for, each holding a role.` : undefined}
            onAdd={add('persona')}
            addLabel="Add a persona"
          >
            <VocabularyTable
              kind="persona"
              current={path}
              rows={personaRows(shown, personas.data ?? [])}
              extra={personaColumns}
              label={`Personas of ${displayNode(path)}`}
              onEdit={(row) => setEditing({ kind: 'persona', node: row.from, entry: editedPersona(row) })}
              onRemove={removal('persona')}
            />
          </Section>
        ) : (
          adding && <TurnOn summary={current} feature="stories.personas" />
        )}
        <Section
          title="Rights"
          hint={adding ? `What the roles of ${displayNode(path)} may do; only roles name rights.` : undefined}
          onAdd={add('right')}
          addLabel="Add a right"
        >
          <VocabularyTable
            kind="right"
            current={path}
            rows={rightRows(shown, rights.data ?? [])}
            extra={rightColumns}
            label={`Rights of ${displayNode(path)}`}
            onEdit={(row) => setEditing({ kind: 'right', node: row.from, entry: editedRight(row) })}
            onRemove={removal('right')}
          />
        </Section>
      </>
    )
  }

  const failure = roles.error ?? personas.error ?? rights.error
  let content
  if (failure) {
    content = <ErrorState message={`Could not read the roles: ${failure.message}`} />
  } else if (roles.isPending || personas.isPending || rights.isPending || nodesPending) {
    content = <LoadingState rows={3} />
  } else if (node === null) {
    const enabled = enabledNodes.map(summaryOf).filter((entry): entry is NodeSummary => entry !== undefined)
    content =
      enabled.length === 0 ? (
        <EmptyState icon={KeyRound} title="No role declared">
          Choose a node in the header to add its first role, once the feature <code>stories.roles</code> is on there.
        </EmptyState>
      ) : (
        enabled.map((entry) => (
          <section key={entry.path} className="space-y-4">
            <h2 className="text-sm font-semibold">
              <span className="font-mono">{displayNode(entry.path)}</span>
            </h2>
            {sections(entry, false)}
          </section>
        ))
      )
  } else if (summary === undefined) {
    content = <p className="text-sm text-muted-foreground">{displayNode(node)} is not a node of the tree.</p>
  } else if (!isFeatureOn(summary.features, 'stories.roles')) {
    content = <TurnOn summary={summary} feature="stories.roles" />
  } else {
    content = <div className="space-y-6">{sections(summary, true)}</div>
  }

  const editedSummary = editing === null ? undefined : summaryOf(editing.node)
  const options = editing?.kind === 'role' ? optionsOf(editedSummary?.rights) : editing?.kind === 'persona' ? optionsOf(editedSummary?.roles) : []
  const pending = removing !== null && remove[removing.kind].isPending

  return (
    <>
      {content}
      {editing && (
        <EntryDialog
          key={`${editing.kind}:${editing.node}:${editing.entry?.id ?? 'new'}`}
          kind={editing.kind}
          node={editing.node}
          entry={editing.entry}
          options={options}
          onClose={() => setEditing(null)}
        />
      )}
      <ConfirmDialog
        open={removing !== null}
        onOpenChange={(open) => !open && setRemoving(null)}
        title={`Remove ${removing?.name ?? ''}?`}
        description={`It leaves the ${removing === null ? 'entries' : `${removing.kind}s`} of this node. Refused while something still names it.`}
        confirmLabel={pending ? 'Removing…' : 'Remove'}
        pending={pending}
        onConfirm={confirmRemove}
      />
      <ConfirmDialog
        open={blocked !== null}
        onOpenChange={(open) => !open && setBlocked(null)}
        title="Still in use"
        description={`Still named by ${(blocked ?? []).join(', ')}. Take it out of them first.`}
        confirmLabel="OK"
        onConfirm={() => setBlocked(null)}
      />
    </>
  )
}

