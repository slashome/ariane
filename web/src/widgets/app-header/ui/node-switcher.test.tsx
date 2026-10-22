import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { useItemFilters } from '@/features/filter-items'
import { makeItem, type NodeSummary } from '@/shared/api'
import { NodeSwitcher } from './node-switcher'

const nodes: NodeSummary[] = ['', 'hermes', 'hermes/courier', 'hermes/agora', 'slashome', 'slashome/ariane'].map((path, index) => ({
  path,
  has_index: true,
  items: index,
  workflow: [],
}))

const items = [
  makeItem({ node: 'hermes', id: 'T1' }),
  makeItem({ node: 'hermes/courier', id: 'T2' }),
  makeItem({ node: 'hermes/courier', id: 'T3' }),
  makeItem({ node: 'hermes/agora', id: 'T4', archived: true }),
  makeItem({ node: 'slashome/ariane', id: 'T5' }),
]

// Opens the node select and reads its options, then closes it.
async function options(): Promise<string[]> {
  await userEvent.click(screen.getByRole('combobox', { name: 'Node' }))
  const labels = (await screen.findAllByRole('option')).map((option) => option.textContent ?? '')
  await userEvent.keyboard('{Escape}')
  return labels
}

function Scope() {
  const { filters } = useItemFilters()
  return <output aria-label="scope">{`${filters.node ?? '*'} ${filters.includeDescendants ? 'with' : 'without'} sub-nodes`}</output>
}

function renderAt(url: string) {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) =>
      new Response(JSON.stringify(url.startsWith('/api/items') ? items : nodes), { headers: { 'Content-Type': 'application/json' } }),
    ),
  )
  const router = createMemoryRouter([{ path: '*', element: (<><NodeSwitcher /><Scope /></>) }], { initialEntries: [url] })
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

describe('NodeSwitcher', () => {
  it('lists the nodes as a tree and shows the full path of the one in scope', async () => {
    renderAt('/?node=hermes/courier')
    await screen.findByText('(2)')
    expect(await options()).toEqual([
      'All nodes',
      '(home) (0)',
      'hermes (1)',
      '├─ agora (0)',
      '└─ courier (2)',
      'slashome (0)',
      '└─ ariane (1)',
    ])
    expect(screen.getByText('hermes/courier')).toBeInTheDocument()
    expect(screen.queryByRole('switch', { name: 'Include the sub-nodes' })).not.toBeInTheDocument()
  })

  it('offers the sub-nodes toggle on a parent, off by default and remembered', async () => {
    renderAt('/?node=hermes')
    const toggle = await screen.findByRole('switch', { name: 'Include the sub-nodes' })
    expect(toggle).toHaveAttribute('aria-checked', 'false')
    expect(screen.getByLabelText('scope')).toHaveTextContent('hermes without sub-nodes')
    await userEvent.click(toggle)
    expect(screen.getByLabelText('scope')).toHaveTextContent('hermes with sub-nodes')
    const withSubNodes = await options()
    expect(withSubNodes).toContain('hermes (3)')
    expect(withSubNodes).toContain('(home) (4)')
    expect(localStorage.getItem('ariane.scope.descendants')).toBe('1')
    await userEvent.click(screen.getByRole('combobox', { name: 'Node' }))
    await userEvent.click(await screen.findByRole('option', { name: 'All nodes' }))
    expect(screen.queryByRole('switch', { name: 'Include the sub-nodes' })).not.toBeInTheDocument()
  })
})

describe('NodeSwitcher counts', () => {
  it('count the archived items when the archive toggle is on', async () => {
    renderAt('/?node=hermes/agora&archived=1')
    await screen.findByText('(1)')
    expect(await options()).toContain('├─ agora (1)')
    expect(screen.getByText('hermes/agora')).toBeInTheDocument()
  })
})
