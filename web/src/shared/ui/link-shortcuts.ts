interface MarkdownNode {
  type: string
  value?: string
  url?: string
  children?: MarkdownNode[]
}

const opaque = new Set(['link', 'linkReference', 'code', 'inlineCode', 'html', 'definition'])

const shortcut = /\[([^[\]\s]+)\]/g

export function linkShortcuts(targets: readonly string[]) {
  const known = new Set(targets)
  return () => (tree: MarkdownNode) => {
    if (known.size > 0) {
      visit(tree, known)
    }
  }
}

function visit(node: MarkdownNode, known: ReadonlySet<string>) {
  if (!node.children || opaque.has(node.type)) {
    return
  }
  node.children = node.children.flatMap((child) => {
    if (child.type === 'text' && child.value !== undefined) {
      return split(child.value, known)
    }
    visit(child, known)
    return [child]
  })
}

export function split(text: string, known: ReadonlySet<string>): MarkdownNode[] {
  const nodes: MarkdownNode[] = []
  let last = 0
  for (const match of text.matchAll(shortcut)) {
    const target = match[1] ?? ''
    if (!known.has(target)) {
      continue
    }
    if (match.index > last) {
      nodes.push({ type: 'text', value: text.slice(last, match.index) })
    }
    nodes.push({ type: 'link', url: target, children: [{ type: 'text', value: target }] })
    last = match.index + match[0].length
  }
  if (last === 0) {
    return [{ type: 'text', value: text }]
  }
  if (last < text.length) {
    nodes.push({ type: 'text', value: text.slice(last) })
  }
  return nodes
}
