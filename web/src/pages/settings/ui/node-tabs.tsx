import { ArrowRight, ArrowUpRight } from 'lucide-react'
import type { ReactNode } from 'react'
import { Link, useLocation } from 'react-router'
import { featureOrigin } from '@/entities/node'
import { useProxy } from '@/entities/proxy'
import type { NodeSummary } from '@/shared/api'
import { routes, scopeSearch, searchParamKeys } from '@/shared/config'
import { displayNode } from '@/shared/lib'

function From({ node, from, none }: { node: string; from: string | null | undefined; none: string }) {
  if (from === null || from === undefined) {
    return <p className="text-xs text-muted-foreground">{none}</p>
  }
  const origin = featureOrigin(node, from)
  return <p className="text-xs text-muted-foreground">{origin.kind === 'own' ? 'Declared in this node.' : `Inherited ${origin.label}.`}</p>
}

function GoTo({ to, node, children }: { to: string; node?: string; children: ReactNode }) {
  const { search } = useLocation()
  const params = new URLSearchParams(scopeSearch(search))
  if (node !== undefined) {
    params.set(searchParamKeys.node, node)
  }
  const text = params.toString()
  return (
    <Link
      to={{ pathname: to, search: text === '' ? '' : `?${text}` }}
      className="inline-flex items-center gap-1 text-xs font-medium underline underline-offset-2 hover:text-primary"
    >
      {children}
      <ArrowRight className="size-3" aria-hidden />
    </Link>
  )
}

function ReadOnly() {
  return <p className="text-xs text-muted-foreground">Read-only here for now: change it in the node.toml.</p>
}

function Table({ label, head, rows }: { label: string; head: string[]; rows: ReactNode[][] }) {
  return (
    <table aria-label={label} className="w-full max-w-3xl text-sm">
      <thead>
        <tr className="text-left text-xs text-muted-foreground">
          {head.map((cell) => (
            <th key={cell} className="py-1 pr-3 font-medium">
              {cell}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row, index) => (
          <tr key={index} className="border-t border-border">
            {row.map((cell, column) => (
              <td key={column} className="py-1.5 pr-3">
                {cell}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

export function PeopleTab({ summary }: { summary: NodeSummary }) {
  const node = summary.path
  const people = Object.entries(summary.people ?? {}).sort(([left], [right]) => left.localeCompare(right))
  const declaring = summary.tracker_from ?? node
  return (
    <div className="space-y-3">
      <p className="text-xs text-muted-foreground">Whom the items of {displayNode(node)} may wait for: its own people, and those it inherits.</p>
      {people.length === 0 ? (
        <p className="rounded-lg border border-dashed border-border p-4 text-sm text-muted-foreground">No one declared for this node.</p>
      ) : (
        <Table
          label="People"
          head={['Name', 'Handle', 'From']}
          rows={people.map(([handle, person]) => [
            <span className="font-medium">{person.name}</span>,
            <code className="font-mono text-xs">{handle}</code>,
            <span className="text-xs text-muted-foreground">{featureOrigin(node, summary.people_from?.[handle]).label}</span>,
          ])}
        />
      )}
      <GoTo to={routes.people} node={declaring}>
        Add, rename or remove people in People
      </GoTo>
    </div>
  )
}

export function RoutesTab({ summary }: { summary: NodeSummary }) {
  const { data: report } = useProxy()
  const routesOfNode = (report?.routes ?? []).filter((route) => route.node === summary.path)
  return (
    <div className="space-y-3">
      <p className="text-xs text-muted-foreground">The local names of the development servers of {displayNode(summary.path)}, never inherited.</p>
      {routesOfNode.length === 0 ? (
        <p className="rounded-lg border border-dashed border-border p-4 text-sm text-muted-foreground">No route declared for this node.</p>
      ) : (
        <Table
          label="Routes"
          head={['Host', 'Port', 'Server']}
          rows={routesOfNode.map((route) => [
            <a
              href={`http://${route.host}`}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 font-mono text-xs underline underline-offset-2 hover:text-primary"
            >
              {route.host}
              <ArrowUpRight className="size-3" aria-hidden />
            </a>,
            <span className="font-mono text-xs">{route.port}</span>,
            <span className="text-xs text-muted-foreground">{route.listening ? 'listening' : 'not listening'}</span>,
          ])}
        />
      )}
      <GoTo to={routes.proxy}>Add, change or remove routes in Proxy</GoTo>
    </div>
  )
}

export function WorkflowTab({ summary }: { summary: NodeSummary }) {
  return (
    <div className="space-y-3">
      <From node={summary.path} from={summary.workflow_from} none="The default workflow: one status per category." />
      <Table
        label="Workflow"
        head={['Id', 'Label', 'Category', 'Stage']}
        rows={summary.workflow.map((status) => [
          <code className="font-mono text-xs">{status.id}</code>,
          status.label,
          <span className="text-xs">{status.category}</span>,
          <span className="text-xs text-muted-foreground">{status.stage ?? '—'}</span>,
        ])}
      />
      <ReadOnly />
    </div>
  )
}

export function TrackerTab({ summary }: { summary: NodeSummary }) {
  const tracker = summary.tracker
  return (
    <div className="space-y-3">
      <From node={summary.path} from={summary.tracker_from} none="No tracker is bound to this node." />
      {tracker && (
        <pre className="max-w-3xl overflow-x-auto rounded-md bg-muted p-3 font-mono text-xs" aria-label="Tracker">
          {JSON.stringify(tracker, null, 2)}
        </pre>
      )}
      <ReadOnly />
    </div>
  )
}

export function FieldsTab({ summary }: { summary: NodeSummary }) {
  const fields = Object.entries(summary.fields ?? {}).sort(([left], [right]) => left.localeCompare(right))
  return (
    <div className="space-y-3">
      <p className="text-xs text-muted-foreground">The custom header keys of the items of {displayNode(summary.path)}, its own and those it inherits.</p>
      {fields.length === 0 ? (
        <p className="rounded-lg border border-dashed border-border p-4 text-sm text-muted-foreground">No custom field.</p>
      ) : (
        <Table
          label="Fields"
          head={['Key', 'Type', 'Values', 'Required']}
          rows={fields.map(([key, field]) => [
            <code className="font-mono text-xs">{key}</code>,
            <span className="text-xs">{field.type}</span>,
            <span className="text-xs text-muted-foreground">{field.values.length === 0 ? '—' : field.values.join(', ')}</span>,
            <span className="text-xs">{field.required ? 'yes' : 'no'}</span>,
          ])}
        />
      )}
      <ReadOnly />
    </div>
  )
}

export function ChangelogTab({ summary }: { summary: NodeSummary }) {
  const changelog = summary.changelog
  return (
    <div className="space-y-3">
      <p className="text-xs text-muted-foreground">How the changelog entry of a release of {displayNode(summary.path)} is written, inherited key by key.</p>
      <dl className="grid max-w-3xl grid-cols-[10rem_1fr] gap-x-3 gap-y-1 text-sm">
        <dt className="text-muted-foreground">Language</dt>
        <dd>{changelog?.language ?? 'en'}</dd>
        <dt className="text-muted-foreground">Audience</dt>
        <dd>{changelog?.audience ?? 'none'}</dd>
      </dl>
      <ReadOnly />
    </div>
  )
}
