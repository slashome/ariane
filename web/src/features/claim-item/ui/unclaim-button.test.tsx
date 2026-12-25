import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { cleanup, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { makeItem, type Item } from '@/shared/api'
import { UnclaimButton } from './unclaim-button'

function renderButton(item: Item) {
  const fetch = vi.fn<(url: string, init?: RequestInit) => Promise<Response>>(async () =>
    new Response(JSON.stringify({ unclaimed: { ...item, claimed_by: null }, held_by: item.claimed_by }), {
      headers: { 'Content-Type': 'application/json' },
    }),
  )
  vi.stubGlobal('fetch', fetch)
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <UnclaimButton item={item} people={{ apollo: { name: 'Apollo Loxias' } }} />
    </QueryClientProvider>,
  )
  return fetch
}

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

describe('UnclaimButton', () => {
  it('appears only on a claimed task', () => {
    renderButton(makeItem())
    expect(screen.queryByRole('button', { name: 'Unclaim' })).not.toBeInTheDocument()
  })

  it('names the holder, warns that an agent may still work, and sends the holder it showed', async () => {
    const fetch = renderButton(makeItem({ id: 'T1', status: 'doing', category: 'in_progress', claimed_by: 'agent:s1/a1' }))
    await userEvent.click(screen.getByRole('button', { name: 'Unclaim' }))
    const dialog = await screen.findByRole('alertdialog', { name: 'Unclaim p#T1?' })
    expect(dialog).toHaveTextContent('agent s1/a1 (agent:s1/a1), an agent that may still be working on it')
    expect(dialog).toHaveTextContent('moves the task back to the first todo status')
    expect(fetch).not.toHaveBeenCalled()
    await userEvent.click(screen.getByRole('button', { name: 'Unclaim' }))
    await waitFor(() => expect(fetch).toHaveBeenCalled())
    const [url, init] = fetch.mock.calls[0] ?? []
    expect(url).toBe('/api/items/unclaim')
    expect(JSON.parse(String(init?.body))).toEqual({ path: 'tree/p/tasks/T1.md', from: 'agent:s1/a1' })
  })

  it('names a person by the name of the directory', async () => {
    renderButton(makeItem({ id: 'T2', claimed_by: 'apollo', category: 'waiting' }))
    await userEvent.click(screen.getByRole('button', { name: 'Unclaim' }))
    const dialog = await screen.findByRole('alertdialog')
    expect(dialog).toHaveTextContent('Apollo Loxias (apollo), who may still be working on it')
    expect(dialog).not.toHaveTextContent('todo status')
  })
})
