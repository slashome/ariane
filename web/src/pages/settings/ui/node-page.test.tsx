import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, RouterProvider } from 'react-router'
import type { NodeSummary, PersonaDirectory, RightDirectory, RoleDirectory } from '@/shared/api'
import { NodeSettingsPage } from './node-page'

const features = { epics: true, stories: true, 'stories.roles': false, 'stories.personas': false, questions: true, reflexions: true, ressources: true }
const unset = { epics: null, stories: null, 'stories.roles': null, 'stories.personas': null, questions: null, reflexions: null, ressources: null }

const nodes: NodeSummary[] = [
  {
    path: 'slashome/pharmakon',
    description: 'A game.',
    workflow: [{ id: 'todo', label: 'To do', category: 'todo' }],
    workflow_from: null,
    items: 0,
    features: { ...features, reflexions: false },
    features_from: { ...unset, reflexions: 'slashome/pharmakon', epics: null },
    estimates: { '1': 2, '2': 4, '3': 10, '5': 24, '8': 48, '13': 80, default: 2, test_ratio: 0.25, tester: 'owner' },
    estimates_from: { '1': null, '2': null, '3': 'slashome', '5': null, '8': null, '13': null, default: 'slashome/pharmakon', test_ratio: null, tester: null },
    releases: [
      { name: '0.1', parking: false, target: '2027-01-15' },
      { name: 'plus-tard', parking: true, target: null },
    ],
    releases_from: 'slashome/pharmakon',
    people: { ann: { name: 'Ann' } },
    people_from: { ann: 'slashome' },
    fields: { mod: { type: 'string', values: [], required: true } },
  },
  {
    path: 'cmc/cmc-lib',
    workflow: [],
    items: 0,
    features: { ...features, 'stories.roles': true, 'stories.personas': true },
    features_from: { ...unset, 'stories.roles': 'cmc', 'stories.personas': 'cmc' },
    rights: { admin: { name: 'Administrer' } },
    rights_from: { admin: 'cmc' },
    roles: { dev: { name: 'Dev', rights: ['admin'] } },
    roles_from: { dev: 'cmc' },
    personas: { 'cmc:dev': { name: 'Développeur', role: 'dev' }, 'lib:int': { name: 'Intégrateur', role: 'dev' } },
    personas_from: { 'cmc:dev': 'cmc', 'lib:int': 'cmc/cmc-lib' },
  },
]

const personas: PersonaDirectory[] = [
  { node: 'cmc', personas: [{ id: 'cmc:dev', name: 'Développeur', role: 'dev', used_by: ['cmc/cmc-lib#S1'] }] },
  { node: 'cmc/cmc-lib', personas: [{ id: 'lib:int', name: 'Intégrateur', role: 'dev', used_by: [] }] },
]

const roles: RoleDirectory[] = [{ node: 'cmc', roles: [{ id: 'dev', name: 'Dev', rights: ['admin'], personas: ['cmc:dev', 'lib:int (cmc/cmc-lib)'], used_by: [] }] }]

const rights: RightDirectory[] = [{ node: 'cmc', rights: [{ id: 'admin', name: 'Administrer', roles: ['dev'] }] }]

function renderAt(url: string) {
  const fetch = vi.fn(async (input: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET'
    let body: unknown = {}
    if (input.startsWith('/api/nodes') && method === 'GET') {
      body = nodes
    } else if (input.startsWith('/api/personas')) {
      body = personas
    } else if (input.startsWith('/api/roles')) {
      body = roles
    } else if (input.startsWith('/api/rights')) {
      body = rights
    } else if (input.startsWith('/api/items')) {
      body = []
    } else if (input.startsWith('/api/proxy')) {
      body = { ok: true, proxy_port: 80, server_port: 4242, checks: [], routes: [{ host: 'game.local', port: 3000, node: 'slashome/pharmakon', declared: true, listening: false }], problems: [] }
    }
    return new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } })
  })
  vi.stubGlobal('fetch', fetch)
  const router = createMemoryRouter([{ path: '/settings/node', element: <NodeSettingsPage /> }], { initialEntries: [url] })
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return { fetch, router }
}

function sent(fetch: ReturnType<typeof vi.fn>, method: string, url: string): unknown[] {
  return fetch.mock.calls
    .filter(([input, init]) => input === url && (init as RequestInit | undefined)?.method === method)
    .map(([, init]) => JSON.parse(String((init as RequestInit).body)) as unknown)
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('the node settings', () => {
  it('asks for a node, and the picker scopes the page to it', async () => {
    const { router } = renderAt('/settings/node')
    expect(await screen.findByText('No node chosen')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Node' })).toHaveTextContent('Choose a node…')
    await userEvent.click(screen.getByRole('button', { name: 'Node' }))
    expect(screen.queryByRole('treeitem', { name: 'All nodes' })).not.toBeInTheDocument()
    await userEvent.click(await screen.findByRole('treeitem', { name: 'cmc/cmc-lib' }))
    expect(new URLSearchParams(router.state.location.search).get('node')).toBe('cmc/cmc-lib')
  })

  it('shows each feature with its origin, and writes a switch at once', async () => {
    const { fetch } = renderAt('/settings/node?node=slashome/pharmakon')
    expect(await screen.findByTestId('node-file')).toHaveTextContent('tree/slashome/pharmakon/node.toml')
    expect(await screen.findByTestId('feature-origin-reflexions')).toHaveTextContent('own')
    expect(screen.getByTestId('feature-reflexions')).toHaveTextContent('off')
    expect(screen.getByTestId('feature-origin-epics')).toHaveTextContent('default')
    expect(within(screen.getByRole('group', { name: 'Reflexions' })).getByRole('button', { name: 'off' })).toHaveAttribute('aria-pressed', 'true')
    expect(within(screen.getByRole('group', { name: 'Epics' })).getByRole('button', { name: 'inherit' })).toHaveAttribute('aria-pressed', 'true')
    await userEvent.click(within(screen.getByRole('group', { name: 'Roles of stories' })).getByRole('button', { name: 'on' }))
    await userEvent.click(within(screen.getByRole('group', { name: 'Reflexions' })).getByRole('button', { name: 'inherit' }))
    await waitFor(() =>
      expect(sent(fetch, 'PATCH', '/api/nodes')).toEqual([
        { node: 'slashome/pharmakon', features: { 'stories.roles': true } },
        { node: 'slashome/pharmakon', features: { reflexions: null } },
      ]),
    )
    expect(screen.getByTestId('inherited-releases')).toHaveTextContent('own')
    expect(screen.getByTestId('inherited-people')).toHaveTextContent('1 from slashome')
  })

  it('saves the description, or removes it when emptied', async () => {
    const { fetch } = renderAt('/settings/node?node=slashome/pharmakon')
    const description = await screen.findByRole('textbox', { name: 'Description' })
    expect(screen.getByRole('button', { name: 'Save the description' })).toBeDisabled()
    await userEvent.clear(description)
    await userEvent.type(description, 'A game of choices.')
    await userEvent.click(screen.getByRole('button', { name: 'Save the description' }))
    await userEvent.clear(description)
    await userEvent.click(screen.getByRole('button', { name: 'Save the description' }))
    await waitFor(() =>
      expect(sent(fetch, 'PATCH', '/api/nodes')).toEqual([
        { node: 'slashome/pharmakon', description: 'A game of choices.' },
        { node: 'slashome/pharmakon', description: null },
      ]),
    )
  })

  it('offers the Roles tab only where the feature is on', async () => {
    renderAt('/settings/node?node=slashome/pharmakon&tab=roles')
    expect(await screen.findByRole('tab', { name: 'General' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.queryByRole('tab', { name: 'Roles' })).toBeNull()
  })

  it('lists the roles, personas and rights of the node, its own and those it inherits', async () => {
    renderAt('/settings/node?node=cmc/cmc-lib&tab=personas')
    expect(await screen.findByRole('tab', { name: 'Roles' })).toHaveAttribute('aria-selected', 'true')
    expect(await screen.findByTestId('role-origin-dev')).toHaveTextContent('from cmc')
    expect(screen.getByTestId('right-origin-admin')).toHaveTextContent('from cmc')
    expect(within(screen.getByRole('table', { name: 'Roles of cmc/cmc-lib' })).getByText('Administrer')).toBeInTheDocument()
    expect(await screen.findByTestId('persona-origin-cmc:dev')).toHaveTextContent('from cmc')
    expect(screen.getByTestId('persona-origin-lib:int')).toHaveTextContent('own')
    expect(screen.getByRole('button', { name: 'Edit Intégrateur' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Edit Développeur' })).toBeNull()
    expect(screen.getAllByRole('link', { name: 'cmc' }).length).toBeGreaterThan(0)
  })

  it('shows where each estimate comes from, writes this node and resets its own keys', async () => {
    const { fetch } = renderAt('/settings/node?node=slashome/pharmakon&tab=sizes')
    expect(await screen.findByTestId('origin-3')).toHaveTextContent('from slashome')
    expect(screen.getByTestId('origin-default')).toHaveTextContent('own')
    expect(screen.getByTestId('origin-8')).toHaveTextContent('default')
    expect(screen.queryByRole('button', { name: 'Reset Size 3' })).toBeNull()
    const eight = screen.getByRole('spinbutton', { name: 'Size 8' })
    await userEvent.clear(eight)
    await userEvent.type(eight, '40{Enter}')
    await userEvent.click(screen.getByRole('button', { name: 'Reset Default size' }))
    await waitFor(() =>
      expect(sent(fetch, 'PATCH', '/api/estimates')).toEqual([
        { node: 'slashome/pharmakon', estimates: { '8': 40 } },
        { node: 'slashome/pharmakon', estimates: { default: null } },
      ]),
    )
  })

  it('lists the releases in order and links to the Releases view', async () => {
    renderAt('/settings/node?node=slashome/pharmakon&tab=releases')
    const releases = await screen.findByRole('list', { name: 'Releases' })
    expect(within(releases).getAllByRole('listitem').map((entry) => entry.textContent)).toEqual(['0.1 · 2027-01-15', 'plus-tard · parking'])
    expect(screen.getByRole('link', { name: 'Plan them in Releases' })).toHaveAttribute('href', '/roadmap/releases?node=slashome%2Fpharmakon')
  })

  it('lists the routes, people, workflow and fields of the node', async () => {
    const { router } = renderAt('/settings/node?node=slashome/pharmakon&tab=routes')
    expect(await screen.findByRole('link', { name: 'game.local' })).toHaveAttribute('href', 'http://game.local')
    await userEvent.click(screen.getByRole('tab', { name: 'People' }))
    expect(within(screen.getByRole('table', { name: 'People' })).getByText('from slashome')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: /in People/ })).toHaveAttribute('href', '/people?node=slashome%2Fpharmakon')
    await userEvent.click(screen.getByRole('tab', { name: 'Workflow' }))
    expect(screen.getByText('The default workflow: one status per category.')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Fields' }))
    expect(within(screen.getByRole('table', { name: 'Fields' })).getByText('mod')).toBeInTheDocument()
    expect(new URLSearchParams(router.state.location.search).get('tab')).toBe('fields')
  })
})
