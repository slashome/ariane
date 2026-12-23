import { ExternalLink } from 'lucide-react'
import { useMemo, type ReactNode } from 'react'
import { pointerFor, PointerLink } from '@/entities/file'
import { ItemLink } from '@/entities/item'
import type { Item, Pointer } from '@/shared/api'
import { isExternalLink, resolveLink } from '@/shared/lib'
import { Markdown } from '@/shared/ui'

const noPointers: Pointer[] = []

export function ItemBody({ item, body, items, pointers = noPointers }: { item: Item; body: string; items: Item[]; pointers?: Pointer[] }) {
  const shortcuts = useMemo(() => pointers.filter((pointer) => pointer.shortcut).map((pointer) => pointer.target), [pointers])
  const renderLink = (href: string, children: ReactNode) => {
    const pointer = pointerFor(pointers, href)
    if (pointer) {
      return (
        <PointerLink node={item.node} pointer={pointer}>
          {children}
        </PointerLink>
      )
    }
    if (isExternalLink(href)) {
      return (
        <a href={href} target="_blank" rel="noreferrer">
          {children}
          <ExternalLink className="ml-0.5 inline size-3 align-baseline" aria-hidden />
        </a>
      )
    }
    const path = resolveLink(item.path, href)
    const target = path === null ? undefined : items.find((entry) => entry.path === path)
    if (target) {
      return (
        <ItemLink item={target} className="text-primary">
          {children}
        </ItemLink>
      )
    }
    return (
      <span className="text-muted-foreground underline decoration-dotted" title={path ?? href}>
        {children}
      </span>
    )
  }
  return body.trim() === '' ? (
    <p className="text-sm text-muted-foreground">This item has no body.</p>
  ) : (
    <Markdown source={body} renderLink={renderLink} shortcuts={shortcuts} />
  )
}
