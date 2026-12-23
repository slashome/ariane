import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { setAppearance, useThemePreview } from '@/entities/theme'
import type { Settings, Theme } from '@/shared/api'
import { DisplaySettingsPage } from './display-page'

const ariane: Theme = { primary: '#3760c9', secondary: '#3760c9' }

function Previewed() {
  const preview = useThemePreview()
  return <output aria-label="preview">{preview ? `${preview.primary} ${preview.secondary}` : 'none'}</output>
}

function renderPage(theme: Theme = ariane) {
  const saved: Settings = { version: 1, theme, dashboard: { pinned: [] } }
  const fetch = vi.fn(async (url: string, init?: RequestInit) => {
    const body = url === '/api/settings/theme' ? { ...saved, theme: JSON.parse(String(init?.body)) } : saved
    return new Response(JSON.stringify(body), { headers: { 'Content-Type': 'application/json' } })
  })
  vi.stubGlobal('fetch', fetch)
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const view = render(
    <QueryClientProvider client={client}>
      <DisplaySettingsPage />
      <Previewed />
    </QueryClientProvider>,
  )
  return { fetch, view }
}

const themeOptions = async () => within(await screen.findByRole('group', { name: 'Theme' }))

afterEach(() => {
  vi.unstubAllGlobals()
  act(() => setAppearance('system'))
})

describe('DisplaySettingsPage', () => {
  it('marks the saved preset, previews another everywhere, then saves it to settings.toml', async () => {
    const { fetch } = renderPage()
    const options = await themeOptions()
    expect(options.getByRole('button', { name: /Ariane/ })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByLabelText('Primary')).not.toBeInTheDocument()
    await userEvent.click(options.getByRole('button', { name: /Teal & coral/ }))
    expect(options.getByRole('button', { name: /Teal & coral/ })).toHaveAttribute('aria-pressed', 'true')
    expect(options.getByRole('button', { name: /Ariane/ })).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByLabelText('preview')).toHaveTextContent('#0f766e #e8604c')
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() =>
      expect(fetch).toHaveBeenCalledWith('/api/settings/theme', expect.objectContaining({ method: 'PUT', body: JSON.stringify({ primary: '#0f766e', secondary: '#e8604c' }) })),
    )
  })

  it('selects Custom with its color fields when the saved colors match no preset', async () => {
    renderPage({ primary: '#aa0000', secondary: '#00aa00' })
    const options = await themeOptions()
    expect(options.getByRole('button', { name: 'Custom' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByLabelText('Primary')).toHaveValue('#aa0000')
    expect(screen.getByLabelText('Secondary')).toHaveValue('#00aa00')
  })

  it('reveals the color fields with Custom, takes a typed color only once complete, and drops the preview when left', async () => {
    const { view } = renderPage()
    await userEvent.click((await themeOptions()).getByRole('button', { name: 'Custom' }))
    const field = screen.getByLabelText('Primary')
    await userEvent.clear(field)
    await userEvent.type(field, '#aa00')
    expect(screen.getByLabelText('preview')).toHaveTextContent('none')
    await userEvent.type(field, '00')
    expect(screen.getByLabelText('preview')).toHaveTextContent('#aa0000 #3760c9')
    view.unmount()
    render(<Previewed />)
    expect(screen.getByLabelText('preview')).toHaveTextContent('none')
  })

  it('switches the appearance at once, and disables the theme under CRT', async () => {
    renderPage()
    const options = await themeOptions()
    expect(options.getByRole('button', { name: /Teal & coral/ })).toBeEnabled()
    await userEvent.click(screen.getByRole('button', { name: 'CRT' }))
    expect(localStorage.getItem('ariane.appearance')).toBe('crt')
    expect(options.getByRole('button', { name: /Teal & coral/ })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Default' })).toBeDisabled()
    expect(screen.getByText(/draws everything in amber, whatever the theme/)).toBeInTheDocument()
    act(() => setAppearance('light'))
    expect(screen.getByRole('button', { name: 'Light' })).toHaveAttribute('aria-pressed', 'true')
    expect(options.getByRole('button', { name: /Teal & coral/ })).toBeEnabled()
  })
})
