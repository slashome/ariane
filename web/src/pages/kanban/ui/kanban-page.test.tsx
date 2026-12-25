import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { makeItem, type NodeSummary, type Schema } from '@/shared/api'
import { KanbanPage } from './kanban-page'

const nodes: NodeSummary[] = [
  {
    path: 'p',
    items: 3,
    workflow: [
      { id: 'todo', label: 'To do', category: 'todo' },
      { id: 'waiting', label: 'Waiting', category: 'waiting' },
      { id: 'done', label: 'Done', category: 'done' },
    ],
    people: { apollo: { name: 'Apollo Loxias' } },
  },
]

const schema: Schema = {
  version: 1,
  categories: [],
  id_prefixes: { epic: 'E', reflexion: 'R', ressource: 'D', story: 'S', task: 'T', question: 'Q', unknown: 'T' },
  keys: [],
  reflexion_statuses: [],
}

const items = [
  makeItem({ id: 'T1', title: 'First' }),
  makeItem({ id: 'T2', title: 'Second' }),
  makeItem({ id: 'T3', title: 'Third', status: 'waiting', category: 'waiting', waiting_for: ['apollo'], waiting_since: '2026-10-20' }),
]

const held = [
  makeItem({ id: 'T4', title: 'Held by a person', claimed_by: 'apollo', availability: 'claimed' }),
  makeItem({ id: 'T5', title: 'Held by an agent', claimed_by: 'agent:3f2a9c1e77b0/a7f3', availability: 'claimed' }),
  makeItem({ id: 'T6', title: 'Concurrent', availability: 'concurrent', concurrent_with: [{ reference: 'p#T4', reason: 'zone' }] }),
]

function renderAt(url: string, listed = items) {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: string) => {
      const body = input.startsWith('/api/nodes')
        ? nodes
        : input.startsWith('/api/items')
          ? listed
          : input.startsWith('/api/schema')
            ? schema
            : {}
      return new Response(JSON.stringify(body), { headers: { 'Content-Type': 'application/json' } })
    }),
  )
  const router = createMemoryRouter([{ path: '/tasks/kanban', element: <KanbanPage /> }], { initialEntries: [url] })
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return router
}

afterEach(() => {
  vi.unstubAllGlobals()
  localStorage.clear()
})

describe('KanbanPage', () => {
  it('shows who a waiting card waits for', async () => {
    renderAt('/tasks/kanban?node=p')
    expect(await screen.findByText(/Apollo Loxias · \d+ d/)).toBeInTheDocument()
  })

  it('shows who holds a card, a person by name and an agent shortened, and the held tasks a card is concurrent with', async () => {
    renderAt('/tasks/kanban?node=p', held)
    expect(await screen.findByTitle('Held by apollo')).toHaveTextContent('Apollo Loxias')
    expect(screen.getByTitle('Held by agent:3f2a9c1e77b0/a7f3')).toHaveTextContent('agent 3f2a9c1e…/a7f3')
    expect(screen.getByTitle('Concurrent with p#T4 (zone)')).toHaveTextContent('Concurrent with T4')
  })

  it('keeps the preview in the URL and steps through the cards', async () => {
    const router = renderAt('/tasks/kanban?node=p')
    await userEvent.click(await screen.findByRole('button', { name: 'Open First' }))
    expect(router.state.location.search).toContain('item=tree%2Fp%2Ftasks%2FT1.md')
    const sheet = await screen.findByRole('dialog')
    expect(within(sheet).getByText('1 / 3')).toBeInTheDocument()
    expect(within(sheet).getByRole('button', { name: 'Previous item' })).toBeDisabled()
    await userEvent.click(within(sheet).getByRole('button', { name: 'Next item' }))
    expect(router.state.location.search).toContain('T2.md')
    expect(within(await screen.findByRole('dialog')).getByText('2 / 3')).toBeInTheDocument()
    await router.navigate(-1)
    expect(router.state.location.search).toContain('T1.md')
  })

  it('opens a card with Enter, the key Space leaves to dragging', async () => {
    const router = renderAt('/tasks/kanban?node=p')
    ;(await screen.findByRole('button', { name: 'Open Second' })).focus()
    await userEvent.keyboard('{Enter}')
    expect(router.state.location.search).toContain('item=tree%2Fp%2Ftasks%2FT2.md')
  })

  it('remembers a folded column', async () => {
    renderAt('/tasks/kanban?node=p')
    await userEvent.click(await screen.findByRole('button', { name: /To do/ }))
    expect(JSON.parse(localStorage.getItem('ariane.kanban.toggled') ?? '[]')).toEqual(['status:todo'])
  })
})
