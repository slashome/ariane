import { useMemo, type ReactNode } from 'react'
import ReactMarkdown, { type Components } from 'react-markdown'
import remarkGfm from 'remark-gfm'
import { cn } from '@/shared/lib'
import { linkShortcuts } from './link-shortcuts'

const plugins = [remarkGfm]
const noShortcuts: readonly string[] = []

export function Markdown({
  source,
  renderLink,
  className,
  shortcuts = noShortcuts,
}: {
  source: string
  renderLink?: (href: string, children: ReactNode) => ReactNode
  className?: string
  shortcuts?: readonly string[]
}) {
  const remarkPlugins = useMemo(() => (shortcuts.length === 0 ? plugins : [...plugins, linkShortcuts(shortcuts)]), [shortcuts])
  const components: Components = renderLink
    ? { a: ({ href, children }) => <>{renderLink(href ?? '', children)}</> }
    : {}
  return (
    <div className={cn('markdown', className)}>
      <ReactMarkdown remarkPlugins={remarkPlugins} components={components}>
        {source}
      </ReactMarkdown>
    </div>
  )
}
