export function displayNode(path: string): string {
  return path === '' ? '(home)' : path
}

export function isWithinNode(path: string, scope: string): boolean {
  return scope === '' || path === scope || path.startsWith(`${scope}/`)
}

export function referenceNode(reference: string): string {
  const hash = reference.lastIndexOf('#')
  return hash < 0 ? '' : reference.slice(0, hash)
}

export function relativeReference(reference: string, relativeTo: string | null): string {
  if (!relativeTo) {
    return reference
  }
  const node = referenceNode(reference)
  if (!isWithinNode(node, relativeTo)) {
    return reference
  }
  const prefixLength = node === relativeTo ? relativeTo.length : relativeTo.length + 1
  return reference.slice(prefixLength)
}
