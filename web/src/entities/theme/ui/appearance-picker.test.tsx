import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { setAppearance } from '../model/appearance'
import { AppearancePicker } from './appearance-picker'

afterEach(() => act(() => setAppearance('system')))

describe('AppearancePicker', () => {
  it('marks the current appearance, System by default', () => {
    act(() => setAppearance('system'))
    render(<AppearancePicker />)
    expect(screen.getByRole('button', { name: 'System' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: 'CRT' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('applies a choice at once and remembers it in the browser', async () => {
    render(<AppearancePicker />)
    await userEvent.click(screen.getByRole('button', { name: 'CRT' }))
    expect(screen.getByRole('button', { name: 'CRT' })).toHaveAttribute('aria-pressed', 'true')
    expect(localStorage.getItem('ariane.appearance')).toBe('crt')
  })

  it('follows a change made elsewhere, such as the command palette', () => {
    render(<AppearancePicker />)
    act(() => setAppearance('dark'))
    expect(screen.getByRole('button', { name: 'Dark' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: 'System' })).toHaveAttribute('aria-pressed', 'false')
  })
})
