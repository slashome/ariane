import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { FilesPage } from './files-page'

type Answer = { status?: number; body: unknown }

function renderPage(url: string, answer: (url: URL) => Answer) {
  const asked: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: string) => {
      const parsed = new URL(input, 'http://localhost')
      asked.push(`${parsed.pathname}${parsed.search}`)
      const { status = 200, body } = answer(parsed)
      return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
    }),
  )
  const router = createMemoryRouter([{ path: '/files', element: <FilesPage /> }], { initialEntries: [url] })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return asked
}

const express = { node: 'hermes/express', from: 'hermes', repositories: [{ repository: 'hermes/express', cloned: true, branch: 'origin/main' }] }

function host(url: URL): Answer {
  const path = url.searchParams.get('path') ?? ''
  if (url.pathname === '/api/files/repositories') {
    return { body: express }
  }
  if (url.pathname === '/api/files/list') {
    const listings: Record<string, unknown[]> = {
      '': [
        { name: 'docs', path: 'docs', kind: 'directory', size: null },
        { name: 'README.md', path: 'README.md', kind: 'file', size: 12 },
      ],
      docs: [
        { name: 'routes.md', path: 'docs/routes.md', kind: 'file', size: 40 },
        { name: 'map.png', path: 'docs/map.png', kind: 'file', size: 2048 },
      ],
    }
    const entries = listings[path]
    return entries ? { body: { repository: 'hermes/express', branch: 'origin/main', path, entries } } : { status: 404, body: { error: 'not a directory' } }
  }
  const contents: Record<string, unknown> = {
    'README.md': { kind: 'text', text: '# Express\n\nSee [the routes](docs/routes.md).\n', size: 12 },
    'docs/routes.md': { kind: 'text', text: '# Routes\n\nNorth, then south.\n', size: 40 },
    'docs/map.png': { kind: 'binary', size: 2048 },
  }
  const content = contents[path]
  return content ? { body: { repository: 'hermes/express', branch: 'origin/main', path, content } } : { status: 404, body: { error: 'not a file' } }
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('FilesPage', () => {
  it('shows the root of the repository with its readme rendered', async () => {
    renderPage('/files?node=hermes%2Fexpress', host)
    expect(await screen.findByRole('heading', { name: 'Express' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'the routes' })).toHaveAttribute(
      'href',
      '/files?node=hermes%2Fexpress&path=docs%2Froutes.md',
    )
    expect(screen.getAllByText('origin/main').length).toBeGreaterThan(0)
  })

  it('opens a pointed Markdown file, its directory unfolded in the tree', async () => {
    renderPage('/files?node=hermes%2Fexpress&repository=hermes%2Fexpress&path=docs%2Froutes.md', host)
    expect(await screen.findByRole('heading', { name: 'Routes' })).toBeInTheDocument()
    expect(await screen.findByRole('link', { name: 'map.png' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'routes.md' })).toHaveAttribute('aria-current', 'page')
  })

  it('says a binary file is not shown', async () => {
    renderPage('/files?node=hermes%2Fexpress&path=docs%2Fmap.png', host)
    expect(await screen.findByText('Not a text file')).toBeInTheDocument()
  })

  it('says when a path is not on the default branch', async () => {
    renderPage('/files?node=hermes%2Fexpress&path=docs%2Fgone.md', host)
    expect(await screen.findByText('docs/gone.md is not on the default branch')).toBeInTheDocument()
  })

  it('explains how to declare repositories and clones', async () => {
    renderPage('/files?node=minos', () => ({ body: { node: 'minos', from: null, repositories: [] } }))
    expect(await screen.findByText('This node names no repository')).toBeInTheDocument()
    vi.unstubAllGlobals()
  })

  it('shows the branch read, and says when the configured one is not fetched', async () => {
    renderPage('/files?node=hermes%2Fexpress', (url) =>
      url.pathname === '/api/files/repositories'
        ? {
            body: {
              ...express,
              repositories: [{ repository: 'hermes/express', cloned: true, branch: 'origin/main', missing_branch: 'develop' }],
            },
          }
        : host(url),
    )
    expect(await screen.findByRole('note')).toHaveTextContent('develop is not fetched in this clone: its default branch is shown.')
  })

  it('asks the file endpoints for the node, so they read its branch', async () => {
    const asked = renderPage('/files?node=hermes%2Fexpress&path=docs%2Froutes.md', host)
    await screen.findByRole('heading', { name: 'Routes' })
    expect(asked).toContain('/api/files/read?node=hermes%2Fexpress&repository=hermes%2Fexpress&path=docs%2Froutes.md')
  })

  it('explains how to record a clone', async () => {
    renderPage('/files?node=hermes', () => ({
      body: { node: 'hermes', from: 'hermes', repositories: [{ repository: 'hermes/site', cloned: false, branch: null }] },
    }))
    expect(await screen.findByText('No clone of hermes/site on this machine')).toBeInTheDocument()
  })
})
