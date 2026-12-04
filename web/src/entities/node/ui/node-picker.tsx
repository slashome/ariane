import { ChevronDown, ChevronRight } from 'lucide-react'
import { Popover } from 'radix-ui'
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import type { NodeSummary } from '@/shared/api'
import { cn, displayNode } from '@/shared/lib'
import { expandNodes, toggleCollapsedNode, useCollapsedNodes } from '../model/collapsed-nodes'
import { ancestorsOf, nodeTree, visibleRows, type TreeRow } from '../lib/node-tree'

const allKey = '*'
const homeKey = '~'
const typeaheadDelay = 500

interface Entry {
  key: string
  value: string | null
  name: string
  level: number
  row?: TreeRow
}

function keyOf(value: string | null): string {
  return value === null ? allKey : value === '' ? homeKey : `node:${value}`
}

function toEntry(row: TreeRow): Entry {
  return { key: keyOf(row.node.path), value: row.node.path, name: row.name, level: row.depth + 1, row }
}

function Count({ value }: { value: number | undefined }) {
  return value === undefined ? null : <span className="text-muted-foreground"> ({value})</span>
}

export function NodePicker({
  label,
  nodes,
  value,
  onChange,
  counts,
  allLabel,
  placeholder = 'Choose a node…',
  emptyMessage = 'No node',
  className,
}: {
  label: string
  nodes: NodeSummary[]
  value: string | null
  onChange: (value: string | null) => void
  counts?: ReadonlyMap<string, number>
  allLabel?: string
  placeholder?: string
  emptyMessage?: string
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const [active, setActive] = useState(keyOf(value))
  const collapsed = useCollapsedNodes()
  const rows = useMemo(() => nodeTree(nodes), [nodes])
  const hasHome = nodes.some((node) => node.path === '')
  const fixed = useMemo<Entry[]>(
    () => [
      ...(allLabel === undefined ? [] : [{ key: allKey, value: null, name: allLabel, level: 1 }]),
      ...(hasHome ? [{ key: homeKey, value: '', name: '(home)', level: 1 }] : []),
    ],
    [allLabel, hasHome],
  )
  const entries = useMemo(() => [...fixed, ...visibleRows(rows, collapsed).map(toEntry)], [fixed, rows, collapsed])
  const searchable = useMemo(() => [...fixed, ...rows.map(toEntry)], [fixed, rows])
  const elements = useRef(new Map<string, HTMLElement>())
  const typed = useRef({ text: '', at: 0 })

  useEffect(() => {
    if (open) {
      elements.current.get(active)?.focus()
    }
  }, [open, active, entries])

  const known = (key: string) => searchable.some((entry) => entry.key === key)
  const changeOpen = (next: boolean) => {
    if (next) {
      expandNodes(ancestorsOf(rows, value))
      const selected = keyOf(value)
      setActive(known(selected) ? selected : (searchable[0]?.key ?? selected))
    }
    setOpen(next)
  }
  const choose = (entry: Entry) => {
    onChange(entry.value)
    setOpen(false)
  }
  const reveal = (entry: Entry) => {
    if (entry.row !== undefined) {
      expandNodes(ancestorsOf(rows, entry.row.node.path))
    }
    setActive(entry.key)
  }
  const typeahead = (character: string, from: number) => {
    const now = Date.now()
    const text = now - typed.current.at < typeaheadDelay ? `${typed.current.text}${character}` : character
    typed.current = { text, at: now }
    const start = text.length === 1 ? from + 1 : from
    const ordered = [...searchable.slice(start), ...searchable.slice(0, start)]
    const match = ordered.find((entry) => entry.name.toLowerCase().startsWith(text.toLowerCase()))
    if (match !== undefined) {
      reveal(match)
    }
  }

  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    const index = entries.findIndex((entry) => entry.key === active)
    const entry = entries[index]
    if (entry === undefined) {
      return
    }
    const row = entry.row
    const expanded = row !== undefined && row.hasChildren && !collapsed.has(row.node.path)
    const move = (to: number) => {
      const target = entries[Math.max(0, Math.min(entries.length - 1, to))]
      if (target !== undefined) {
        setActive(target.key)
      }
    }
    switch (event.key) {
      case 'ArrowDown':
        move(index + 1)
        break
      case 'ArrowUp':
        move(index - 1)
        break
      case 'Home':
        move(0)
        break
      case 'End':
        move(entries.length - 1)
        break
      case 'ArrowRight':
        if (row?.hasChildren && !expanded) {
          toggleCollapsedNode(row.node.path)
        } else if (expanded) {
          move(index + 1)
        }
        break
      case 'ArrowLeft':
        if (expanded) {
          toggleCollapsedNode(row.node.path)
        } else if (row !== undefined && row.parent !== null) {
          setActive(keyOf(row.parent))
        }
        break
      case 'Enter':
      case ' ':
        choose(entry)
        break
      default:
        if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
          typeahead(event.key, searchable.findIndex((candidate) => candidate.key === active))
          break
        }
        return
    }
    event.preventDefault()
  }

  const count = value === null ? undefined : counts?.get(value)
  return (
    <Popover.Root open={open} onOpenChange={changeOpen}>
      <Popover.Trigger
        aria-label={label}
        className={cn(
          'inline-flex h-9 items-center justify-between gap-2 rounded-md border border-border bg-background pr-2.5 pl-2.5 text-left text-sm focus-visible:outline-2 focus-visible:outline-ring',
          className,
        )}
      >
        <span className="min-w-0 truncate font-mono text-xs">
          {value === null ? (
            allLabel ?? <span className="text-muted-foreground">{placeholder}</span>
          ) : (
            <>
              {displayNode(value)}
              <Count value={count} />
            </>
          )}
        </span>
        <ChevronDown className="size-4 shrink-0 text-muted-foreground" aria-hidden />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          align="start"
          sideOffset={4}
          onOpenAutoFocus={(event) => {
            event.preventDefault()
            elements.current.get(active)?.focus()
          }}
          className="z-50 max-h-[min(32rem,var(--radix-popover-content-available-height))] min-w-(--radix-popover-trigger-width) overflow-y-auto rounded-md border border-border bg-popover p-1 text-sm shadow-lg"
        >
          {entries.length === 0 ? (
            <div className="px-2 py-1.5 text-xs text-muted-foreground">{emptyMessage}</div>
          ) : (
            <ul role="tree" aria-label={label} onKeyDown={onKeyDown}>
              {entries.map((entry) => {
                const row = entry.row
                const expanded = row !== undefined && row.hasChildren && !collapsed.has(row.node.path)
                const selected = entry.key === keyOf(value)
                return (
                  <li
                    key={entry.key}
                    ref={(element) => {
                      if (element === null) {
                        elements.current.delete(entry.key)
                      } else {
                        elements.current.set(entry.key, element)
                      }
                    }}
                    role="treeitem"
                    aria-level={entry.level}
                    aria-selected={selected}
                    aria-expanded={row?.hasChildren ? expanded : undefined}
                    tabIndex={entry.key === active ? 0 : -1}
                    onClick={() => choose(entry)}
                    onFocus={() => setActive(entry.key)}
                    className={cn(
                      'flex cursor-pointer items-center rounded px-2 py-1 font-mono text-xs whitespace-pre outline-none select-none hover:bg-muted focus-visible:bg-muted',
                      selected && 'font-semibold',
                    )}
                  >
                    {row !== undefined && (
                      <span className="text-muted-foreground/60" aria-hidden>
                        {row.prefix}
                      </span>
                    )}
                    {row?.hasChildren ? (
                      <button
                        type="button"
                        tabIndex={-1}
                        aria-label={`${expanded ? 'Collapse' : 'Expand'} ${displayNode(row.node.path)}`}
                        onMouseDown={(event) => event.preventDefault()}
                        onClick={(event) => {
                          event.stopPropagation()
                          setActive(entry.key)
                          toggleCollapsedNode(row.node.path)
                        }}
                        className="mr-1 inline-flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-border hover:text-foreground"
                      >
                        <ChevronRight className={cn('size-3 transition-transform', expanded && 'rotate-90')} aria-hidden />
                      </button>
                    ) : (
                      <span className="mr-1 inline-block size-4 shrink-0" aria-hidden />
                    )}
                    {entry.name}
                    {entry.value !== null && <Count value={counts?.get(entry.value) ?? (counts === undefined ? undefined : 0)} />}
                  </li>
                )
              })}
            </ul>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  )
}
