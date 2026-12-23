import { ChevronRight, File, FileText, Folder, FolderOpen, FolderTree, GitBranch, Link2, Package } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { Link, useSearchParams } from 'react-router'
import { formatSize, useFile, useListing, useRepositories } from '@/entities/file'
import { ApiError, type FileEntry, type FileKind, type HostRepository } from '@/shared/api'
import { filesSearch, routes } from '@/shared/config'
import { cn, displayNode, isExternalLink } from '@/shared/lib'
import { EmptyState, ErrorState, LoadingState, Markdown, PageHeader } from '@/shared/ui'
import { ancestorsOf, chooseRepository, isMarkdown, linkedPath, nameOf, readmeOf } from '../model/paths'

const kindIcons: Record<FileKind, typeof File> = {
  file: File,
  directory: Folder,
  link: Link2,
  submodule: Package,
}

function useFilesPlace() {
  const [params] = useSearchParams()
  const node = params.get('node') ?? ''
  const repository = params.get('repository')
  const path = (params.get('path') ?? '').replace(/\/+$/, '')
  const to = (place: { repository?: string | null; path?: string | null }) => ({
    pathname: routes.files,
    search: filesSearch({ node, repository: place.repository ?? repository, path: place.path ?? '' }),
  })
  return { node, repository, path, to }
}

export function FilesPage() {
  const place = useFilesPlace()
  const { data, isPending, error } = useRepositories(place.node)
  const repositories = data?.repositories ?? []
  const chosen = chooseRepository(repositories, place.repository)
  return (
    <div className="flex min-h-0 flex-col gap-5 p-6">
      <PageHeader
        title="Files"
        description={
          chosen?.branch
            ? `The host repositories of ${displayNode(place.node)}, read-only, on ${chosen.branch} as last fetched.`
            : `The host repositories of ${displayNode(place.node)}, read-only.`
        }
        actions={repositories.length > 1 ? <RepositoryPicker repositories={repositories} chosen={chosen} /> : undefined}
      />
      {error ? (
        <ErrorState message={`Could not load the repositories: ${error.message}`} />
      ) : isPending ? (
        <LoadingState rows={4} />
      ) : chosen === null ? (
        <EmptyState icon={FolderTree} title="This node names no repository">
          <p>
            Declare its host repositories in its <code>node.toml</code>: <code>repositories = ["owner/repo"]</code>. A node
            without them uses its nearest parent's.
          </p>
        </EmptyState>
      ) : !chosen.cloned ? (
        <EmptyState icon={FolderTree} title={`No clone of ${chosen.repository} on this machine`}>
          <p>
            Ariane records a clone when it runs inside it. You can also add it under <code>[clones]</code> of{' '}
            <code>config.toml</code>: <code>"{chosen.repository}" = "~/path/to/clone"</code>.
          </p>
        </EmptyState>
      ) : (
        <Explorer repository={chosen} />
      )}
    </div>
  )
}

function RepositoryPicker({ repositories, chosen }: { repositories: HostRepository[]; chosen: HostRepository | null }) {
  const { to } = useFilesPlace()
  return (
    <nav aria-label="Repositories" className="flex flex-wrap gap-1.5">
      {repositories.map((entry) => (
        <Link
          key={entry.repository}
          to={to({ repository: entry.repository, path: '' })}
          aria-current={entry.repository === chosen?.repository ? 'page' : undefined}
          className={cn(
            'rounded-full border border-border px-2.5 py-0.5 font-mono text-xs text-muted-foreground hover:bg-muted hover:text-foreground',
            entry.repository === chosen?.repository && 'border-accent bg-accent/15 text-foreground',
          )}
        >
          {entry.repository}
        </Link>
      ))}
    </nav>
  )
}

function Explorer({ repository }: { repository: HostRepository }) {
  const { path } = useFilesPlace()
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set(ancestorsOf(path)))
  const toggle = (directory: string) =>
    setExpanded((current) => {
      const next = new Set(current)
      if (next.has(directory) && directory === path) {
        next.delete(directory)
      } else {
        next.add(directory)
      }
      return next
    })
  return (
    <div className="grid min-h-0 gap-5 lg:grid-cols-[18rem_minmax(0,1fr)]">
      <nav aria-label="Files" className="min-h-0 overflow-auto rounded-lg border border-border bg-background p-2 lg:max-h-[calc(100vh-11rem)]">
        <p className="flex items-center gap-1.5 px-2 pb-1.5 text-xs text-muted-foreground" title="The branch read, as last fetched">
          <GitBranch className="size-3.5" aria-hidden />
          <span className="truncate font-mono">{repository.branch}</span>
        </p>
        {repository.missing_branch && (
          <p role="note" className="mx-2 mb-1.5 rounded-md bg-amber-500/15 px-2 py-1 text-xs text-amber-700 dark:text-amber-300">
            <span className="font-mono">{repository.missing_branch}</span> is not fetched in this clone: its default branch is shown.
          </p>
        )}
        <TreeLevel repository={repository.repository} directory="" depth={0} expanded={expanded} toggle={toggle} />
      </nav>
      <section aria-label="File" className="min-w-0">
        <Breadcrumb repository={repository.repository} />
        <EntryView repository={repository.repository} />
      </section>
    </div>
  )
}

function TreeLevel({
  repository,
  directory,
  depth,
  expanded,
  toggle,
}: {
  repository: string
  directory: string
  depth: number
  expanded: Set<string>
  toggle: (directory: string) => void
}) {
  const { node, path, to } = useFilesPlace()
  const { data, isPending, error } = useListing(node, repository, directory)
  const indent = { paddingLeft: `${0.5 + depth * 0.9}rem` }
  if (isPending) {
    return <p className="px-2 py-1 text-xs text-muted-foreground" style={indent}>Loading…</p>
  }
  if (error) {
    return <p className="px-2 py-1 text-xs text-red-700 dark:text-red-300" style={indent}>{error.message}</p>
  }
  return (
    <ul>
      {data.entries.map((entry) => {
        const open = entry.kind === 'directory' && expanded.has(entry.path)
        const Icon = entry.kind === 'directory' ? (open ? FolderOpen : Folder) : entry.kind === 'file' && isMarkdown(entry.name) ? FileText : kindIcons[entry.kind]
        return (
          <li key={entry.path}>
            <div className="flex items-center">
              <Link
                to={to({ path: entry.path })}
                onClick={() => entry.kind === 'directory' && toggle(entry.path)}
                aria-current={entry.path === path ? 'page' : undefined}
                aria-expanded={entry.kind === 'directory' ? open : undefined}
                className={cn(
                  'flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 pr-2 text-sm text-muted-foreground hover:bg-muted hover:text-foreground',
                  entry.path === path && 'bg-accent/15 font-medium text-foreground',
                )}
                style={indent}
              >
                <Icon className="size-4 shrink-0" aria-hidden />
                <span className="truncate">{entry.name}</span>
              </Link>
            </div>
            {open && <TreeLevel repository={repository} directory={entry.path} depth={depth + 1} expanded={expanded} toggle={toggle} />}
          </li>
        )
      })}
    </ul>
  )
}

function Breadcrumb({ repository }: { repository: string }) {
  const { path, to } = useFilesPlace()
  return (
    <nav aria-label="Path" className="mb-3 flex flex-wrap items-center gap-1 font-mono text-xs text-muted-foreground">
      <Link to={to({ path: '' })} className="hover:text-foreground">
        {repository}
      </Link>
      {ancestorsOf(path).map((segment) => (
        <span key={segment} className="flex items-center gap-1">
          <ChevronRight className="size-3" aria-hidden />
          {segment === path ? (
            <span className="text-foreground">{nameOf(segment)}</span>
          ) : (
            <Link to={to({ path: segment })} className="hover:text-foreground">
              {nameOf(segment)}
            </Link>
          )}
        </span>
      ))}
    </nav>
  )
}

function EntryView({ repository }: { repository: string }) {
  const { node, path } = useFilesPlace()
  const listing = useListing(node, repository, path)
  const notDirectory = listing.error instanceof ApiError && listing.error.status === 404 && path !== ''
  const file = useFile(node, repository, path, notDirectory)
  if (listing.isPending) {
    return <LoadingState rows={6} />
  }
  if (listing.data) {
    return <DirectoryView repository={repository} entries={listing.data.entries} />
  }
  if (!notDirectory) {
    return <ErrorState message={listing.error?.message ?? 'Could not read this path.'} />
  }
  if (file.isPending) {
    return <LoadingState rows={6} />
  }
  if (file.error) {
    return file.error instanceof ApiError && file.error.status === 404 ? (
      <EmptyState icon={File} title={`${path} is not on the default branch`}>
        <p>It may live on a branch not merged yet, or the clone may not be fetched since it was added.</p>
      </EmptyState>
    ) : (
      <ErrorState message={file.error.message} />
    )
  }
  const { content } = file.data
  switch (content.kind) {
    case 'text':
      return isMarkdown(path) ? (
        <Document path={path} text={content.text} />
      ) : (
        <pre className="overflow-auto rounded-lg border border-border bg-muted/40 p-4 font-mono text-xs leading-relaxed">{content.text}</pre>
      )
    case 'binary':
      return <Notice title="Not a text file">This file holds binary data ({formatSize(content.size)}); it is not shown.</Notice>
    case 'too_large':
      return <Notice title="Too large to show">This file weighs {formatSize(content.size)}; only files up to 1 MB are shown.</Notice>
    case 'link':
      return (
        <Notice title="Symbolic link">
          It points to <code>{content.target}</code>, which is never followed.
        </Notice>
      )
    case 'submodule':
      return <Notice title="Submodule">Its files live in another repository, which is not shown here.</Notice>
  }
}

function Notice({ title, children }: { title: string; children: ReactNode }) {
  return (
    <EmptyState icon={File} title={title}>
      <p>{children}</p>
    </EmptyState>
  )
}

function Document({ path, text }: { path: string; text: string }) {
  const { to } = useFilesPlace()
  const renderLink = (href: string, children: ReactNode) => {
    if (isExternalLink(href)) {
      return (
        <a href={href} target="_blank" rel="noreferrer">
          {children}
        </a>
      )
    }
    const target = linkedPath(path, href)
    return target === null ? <span>{children}</span> : <Link to={to({ path: target })}>{children}</Link>
  }
  return (
    <div className="rounded-lg border border-border bg-background p-6">
      <Markdown source={text} renderLink={renderLink} />
    </div>
  )
}

function DirectoryView({ repository, entries }: { repository: string; entries: FileEntry[] }) {
  const { path, to } = useFilesPlace()
  const readme = readmeOf(entries.filter((entry) => entry.kind === 'file').map((entry) => entry.name))
  const readmePath = readme === null ? null : path === '' ? readme : `${path}/${readme}`
  return (
    <div className="flex flex-col gap-5">
      {entries.length === 0 ? (
        <EmptyState icon={Folder} title="Empty directory" />
      ) : (
        <ul className="divide-y divide-border rounded-lg border border-border bg-background">
          {entries.map((entry) => {
            const Icon = kindIcons[entry.kind]
            return (
              <li key={entry.path}>
                <Link to={to({ path: entry.path })} className="flex items-center gap-2.5 px-3 py-2 text-sm hover:bg-muted">
                  <Icon className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                  <span className="truncate">{entry.name}</span>
                  {entry.kind === 'file' && entry.size !== null && (
                    <span className="ml-auto text-xs text-muted-foreground tabular-nums">{formatSize(entry.size)}</span>
                  )}
                </Link>
              </li>
            )
          })}
        </ul>
      )}
      {readmePath !== null && <Readme repository={repository} path={readmePath} />}
    </div>
  )
}

function Readme({ repository, path }: { repository: string; path: string }) {
  const { node } = useFilesPlace()
  const { data } = useFile(node, repository, path)
  if (data?.content.kind !== 'text') {
    return null
  }
  return <Document path={path} text={data.content.text} />
}
