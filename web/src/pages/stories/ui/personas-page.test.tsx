import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { makeItem, type NodeSummary, type PersonaDirectory } from '@/shared/api'
import { PersonasPage } from './personas-page'

const personas: PersonaDirectory[] = [{ node: 'cmc', personas: [{ id: 'user:rh', name: 'Responsable RH', description: 'Reads the **exports**.', used_by: ['cmc/lib#S1'] }] }]

const features = { epics: true, stories: true, 'stories.personas': true, questions: true, reflexions: true, ressources: true }
const from = { epics: null, stories: null, 'stories.personas': 'cmc', questions: null, reflexions: null, ressources: null }

const nodes: NodeSummary[] = [
  { path: 'cmc', items: 0, workflow: [], features, features_from: from, personas: { 'user:rh': { name: 'Responsable RH', description: 'Reads the **exports**.' } }, personas_from: { 'user:rh': 'cmc' } },
  { path: 'cmc/lib', items: 1, workflow: [], features, features_from: from, personas: { 'user:rh': { name: 'Responsable RH', description: 'Reads the **exports**.' } }, personas_from: { 'user:rh': 'cmc' } },
  { path: 'site', items: 0, workflow: [], features: { ...features, 'stories.personas': false }, features_from: { ...from, 'stories.personas': null } },
]

function renderPage(url: string) {
  const fetch = vi.fn(async (input: string, init?: RequestInit) => {
    void init
    const body = input.startsWith('/api/personas')
      ? personas
      : input.startsWith('/api/nodes')
        ? nodes
        : input.startsWith('/api/items')
          ? [makeItem({ node: 'cmc/lib', id: 'S1', kind: 'story', title: 'Exporter les résultats', personas: ['user:rh'] })]
          : []
    return new Response(JSON.stringify(body), { headers: { 'Content-Type': 'application/json' } })
  })
  vi.stubGlobal('fetch', fetch)
  const router = createMemoryRouter([{ path: '/stories/personas', element: <PersonasPage /> }], { initialEntries: [url] })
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

describe('PersonasPage', () => {
  it('lists the personas of every node where they are on, with the stories written for them', async () => {
    renderPage('/stories/personas')
    expect(await screen.findByText('Responsable RH')).toBeInTheDocument()
    expect(screen.getByText('cmc/lib#S1')).toBeInTheDocument()
    expect(screen.getByText('exports').tagName).toBe('STRONG')
  })

  it('marks an inherited persona and adds one to the chosen node', async () => {
    const fetch = renderPage('/stories/personas?node=cmc/lib')
    expect(await screen.findByTestId('persona-origin-user:rh')).toHaveTextContent('from cmc')
    await userEvent.click(screen.getByRole('button', { name: /Add a persona/ }))
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), 'Développeur CMC')
    await userEvent.type(screen.getByRole('textbox', { name: /^Id/ }), 'cmc:dev')
    await userEvent.type(screen.getByRole('textbox', { name: /^Description/ }), 'Builds the **site**.{enter}Ships weekly.')
    await userEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() =>
      expect(posted(fetch, '/api/personas')).toEqual([
        { node: 'cmc/lib', id: 'cmc:dev', name: 'Développeur CMC', description: 'Builds the **site**.\nShips weekly.' },
      ]),
    )
  })

  it('edits a description and clears it with an empty one', async () => {
    const fetch = renderPage('/stories/personas?node=cmc')
    await userEvent.click(await screen.findByRole('button', { name: 'Edit Responsable RH' }))
    const description = screen.getByRole('textbox', { name: /^Description/ })
    expect(description).toHaveValue('Reads the **exports**.')
    await userEvent.clear(description)
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(posted(fetch, '/api/personas')).toEqual([{ node: 'cmc', id: 'user:rh', name: 'Responsable RH', description: '' }]))
  })

  it('offers to turn the personas on where they are off', async () => {
    const fetch = renderPage('/stories/personas?node=site')
    await userEvent.click(await screen.findByRole('button', { name: 'Turn personas on here' }))
    await waitFor(() => expect(posted(fetch, '/api/nodes')).toEqual([{ node: 'site', features: { 'stories.personas': true } }]))
  })
})
