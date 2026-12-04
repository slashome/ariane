export interface CodeLink {
  label: string
  url: string | null
}

export function branchLink(entry: string): CodeLink {
  const separator = entry.indexOf(':')
  if (separator < 0) {
    return { label: entry, url: null }
  }
  const repository = entry.slice(0, separator)
  const branch = entry.slice(separator + 1)
  const url = repository.startsWith('local/') ? null : `https://github.com/${repository}/tree/${branch.split('/').map(encodeURIComponent).join('/')}`
  return { label: entry, url }
}

export function pullRequestLink(url: string): CodeLink {
  const match = /^https:\/\/[^/]+\/([^/]+\/[^/]+)\/pull\/(\d+)/.exec(url)
  return { label: match ? `${match[1]}#${match[2]}` : url, url }
}
