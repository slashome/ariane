import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Clamped } from './clamped'

function measuring(scrollHeight: number, clientHeight: number) {
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(scrollHeight)
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(clientHeight)
}

afterEach(() => vi.restoreAllMocks())

describe('Clamped', () => {
  it('clamps its content to three lines and offers to show the rest when it overflows', () => {
    measuring(120, 54)
    render(<Clamped>A long description</Clamped>)
    expect(screen.getByText('A long description')).toHaveClass('line-clamp-3')
    expect(screen.getByRole('button', { name: 'Show more' })).toHaveAttribute('aria-expanded', 'false')
  })

  it('expands the content and collapses it back with the same button', async () => {
    measuring(120, 54)
    render(<Clamped>A long description</Clamped>)
    const toggle = screen.getByRole('button', { name: 'Show more' })
    await userEvent.click(toggle)
    expect(screen.getByText('A long description')).not.toHaveClass('line-clamp-3')
    expect(toggle).toHaveAccessibleName('Show less')
    expect(toggle).toHaveAttribute('aria-expanded', 'true')
    await userEvent.click(toggle)
    expect(screen.getByText('A long description')).toHaveClass('line-clamp-3')
    expect(toggle).toHaveAttribute('aria-expanded', 'false')
  })

  it('shows no button when the content fits in three lines', () => {
    measuring(36, 36)
    render(<Clamped>Short</Clamped>)
    expect(screen.getByText('Short')).toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})
