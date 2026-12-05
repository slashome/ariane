import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { makeItem, type NodeSummary, type PersonaDirectory, type RightDirectory, type RoleDirectory } from '@/shared/api'
import { RolesPage } from './roles-page'

const personas: PersonaDirectory[] = [
  { node: 'cmc', personas: [{ id: 'user:rh', name: 'Responsable RH', description: 'Reads the **exports**.', role: 'hr', used_by: ['cmc/lib#S1'] }] },
]

const roles: RoleDirectory[] = [
  { node: 'cmc', roles: [{ id: 'hr', name: 'RH', description: 'Runs the surveys.', rights: ['export'], personas: ['user:rh'], used_by: ['cmc/lib#S1'] }] },
]

const rights: RightDirectory[] = [{ node: 'cmc', rights: [{ id: 'export', name: 'Exporter', roles: ['hr'] }, { id: 'cmc:admin', name: 'Administrer', roles: [] }] }]

const features = { epics: true, stories: true, 'stories.roles': true, 'stories.personas': true, questions: true, reflexions: true, ressources: true }
const from = { epics: null, stories: null, 'stories.roles': 'cmc', 'stories.personas': 'cmc', questions: null, reflexions: null, ressources: null }

const declared = {
  rights: { export: { name: 'Exporter' }, 'cmc:admin': { name: 'Administrer' } },
  rights_from: { export: 'cmc', 'cmc:admin': 'cmc' },
  roles: { hr: { name: 'RH', description: 'Runs the surveys.', rights: ['export'] } },
  roles_from: { hr: 'cmc' },
  personas: { 'user:rh': { name: 'Responsable RH', description: 'Reads the **exports**.', role: 'hr' } },
  personas_from: { 'user:rh': 'cmc' },
}

const nodes: NodeSummary[] = [
  { path: 'cmc', items: 0, workflow: [], features, features_from: from, ...declared },
  { path: 'cmc/lib', items: 1, workflow: [], features, features_from: from, ...declared },
  { path: 'cmc/web', items: 0, workflow: [], features: { ...features, 'stories.personas': false }, features_from: { ...from, 'stories.personas': 'cmc/web' }, ...declared, personas: {}, personas_from: {} },
  { path: 'site', items: 0, workflow: [], features: { ...features, 'stories.roles': false }, features_from: { ...from, 'stories.roles': null } },
]

function renderPage(url: string) {
  const fetch = vi.fn(async (input: string, init?: RequestInit) => {
    void init
    const body = input.startsWith('/api/personas')
      ? personas
      : input.startsWith('/api/roles')
        ? roles
        : input.startsWith('/api/rights')
          ? rights
          : input.startsWith('/api/nodes')
            ? nodes
            : input.startsWith('/api/items')
              ? [makeItem({ node: 'cmc/lib', id: 'S1', kind: 'story', title: 'Exporter les résultats', roles: ['hr'], personas: ['user:rh'] })]
              : []
    return new Response(JSON.stringify(body), { headers: { 'Content-Type': 'application/json' } })
  })
  vi.stubGlobal('fetch', fetch)
  const router = createMemoryRouter([{ path: '/stories/roles', element: <RolesPage /> }], { initialEntries: [url] })
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return fetch
}

function posted(fetch: ReturnType<typeof vi.fn>, url: string): unknown[] {
  return fetch.mock.calls
    .filter(([input, init]) => input === url && ['POST', 'PATCH'].includes((init as RequestInit | undefined)?.method ?? 'GET'))
    .map(([, init]) => JSON.parse(String((init as RequestInit).body)) as unknown)
}

afterEach(() => vi.unstubAllGlobals())

describe('RolesPage', () => {
  it('lists the roles, personas and rights of every node where roles are on, with the stories relative to that node', async () => {
    renderPage('/stories/roles')
    expect(await screen.findByRole('heading', { name: 'Roles and personas' })).toBeInTheDocument()
    const rolesTable = await screen.findByRole('table', { name: 'Roles of cmc' })
    expect(within(rolesTable).getByText('Exporter')).toBeInTheDocument()
    expect(within(rolesTable).getByText('user:rh')).toBeInTheDocument()
    expect(within(rolesTable).getByText('lib#S1')).toBeInTheDocument()
    expect(await within(rolesTable).findByTitle('Exporter les résultats · cmc/lib#S1')).toBeInTheDocument()
    const personasTable = screen.getByRole('table', { name: 'Personas of cmc' })
    expect(within(personasTable).getByText('Responsable RH')).toBeInTheDocument()
    expect(within(personasTable).getByText('RH')).toBeInTheDocument()
    expect(within(personasTable).getByText('exports').tagName).toBe('STRONG')
    expect(within(personasTable).getByText('lib#S1')).toBeInTheDocument()
    expect(await within(personasTable).findByTitle('Exporter les résultats · cmc/lib#S1')).toBeInTheDocument()
    expect(within(screen.getByRole('table', { name: 'Rights of cmc' })).getByText('Administrer')).toBeInTheDocument()
    expect(screen.queryByText('site')).toBeNull()
  })

  it('adds a persona holding a role to the chosen node, the stories shown relative to it', async () => {
    const fetch = renderPage('/stories/roles?node=cmc/lib')
    expect(await screen.findByTestId('persona-origin-user:rh')).toHaveTextContent('from cmc')
    expect(within(screen.getByRole('table', { name: 'Personas of cmc/lib' })).getByText('#S1')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: /Add a persona/ }))
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), 'Rachel')
    await userEvent.type(screen.getByRole('textbox', { name: /^Id/ }), 'rachel')
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await userEvent.selectOptions(screen.getByRole('combobox', { name: /^Role/ }), 'hr')
    await userEvent.type(screen.getByRole('textbox', { name: /^Description/ }), 'Builds the **site**.')
    await userEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() =>
      expect(posted(fetch, '/api/personas')).toEqual([{ node: 'cmc/lib', id: 'rachel', name: 'Rachel', description: 'Builds the **site**.', role: 'hr' }]),
    )
  })

  it('adds a role with its rights and changes the rights of another', async () => {
    const fetch = renderPage('/stories/roles?node=cmc')
    await userEvent.click(await screen.findByRole('button', { name: /Add a role/ }))
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), 'Admin')
    await userEvent.type(screen.getByRole('textbox', { name: /^Id/ }), 'cmc:admin')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Administrer' }))
    await userEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() => expect(posted(fetch, '/api/roles')).toEqual([{ node: 'cmc', id: 'cmc:admin', name: 'Admin', rights: ['cmc:admin'] }]))
    await userEvent.click(screen.getByRole('button', { name: 'Edit RH' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Exporter' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(posted(fetch, '/api/roles')).toHaveLength(2))
    expect(posted(fetch, '/api/roles')[1]).toEqual({ node: 'cmc', id: 'hr', name: 'RH', rights: [] })
  })

  it('renames a right', async () => {
    const fetch = renderPage('/stories/roles?node=cmc')
    await userEvent.click(await screen.findByRole('button', { name: 'Edit Exporter' }))
    const id = screen.getByRole('textbox', { name: /^Id/ })
    await userEvent.clear(id)
    await userEvent.type(id, 'data:export')
    expect(screen.getByText(/Renaming rewrites the 1 role holding it/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(posted(fetch, '/api/rights')).toEqual([{ node: 'cmc', id: 'export', name: 'Exporter', rename_to: 'data:export' }]))
  })

  it('offers to turn the roles on, and the personas, where they are off', async () => {
    const fetch = renderPage('/stories/roles?node=site')
    await userEvent.click(await screen.findByRole('button', { name: 'Turn roles on here' }))
    await waitFor(() => expect(posted(fetch, '/api/nodes')).toEqual([{ node: 'site', features: { 'stories.roles': true } }]))
  })

  it('keeps the roles of a node whose personas are off, and offers to turn them on', async () => {
    renderPage('/stories/roles?node=cmc/web')
    expect(await screen.findByRole('table', { name: 'Roles of cmc/web' })).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Personas of cmc/web' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Turn personas on here' })).toBeInTheDocument()
  })
})
