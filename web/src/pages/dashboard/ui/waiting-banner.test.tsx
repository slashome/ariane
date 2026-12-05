import { cleanup, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { WaitingBanner } from './waiting-banner'

afterEach(cleanup)

function renderBanner(props: Parameters<typeof WaitingBanner>[0]) {
  return render(
    <MemoryRouter>
      <WaitingBanner {...props} />
    </MemoryRouter>,
  )
}

describe('WaitingBanner', () => {
  it('sums up the questions waiting for the owner on one line that opens them across the tree', () => {
    renderBanner({ owner: 'slashome', anyOpen: true, tally: { waiting: 26, blocking: 9 }, outside: 20 })
    const link = screen.getByRole('link', { name: /26 questions waiting for you/ })
    expect(link).toHaveAttribute('href', '/questions?status=open&mine=1')
    expect(link).toHaveTextContent('26 questions waiting for you·9 blocking— 20 outside pinned nodes')
    expect(screen.getByText('9 blocking')).toHaveClass('text-red-700')
  })

  it('says neither blocking nor outside when there is none', () => {
    renderBanner({ owner: 'slashome', anyOpen: true, tally: { waiting: 1, blocking: 0 }, outside: 0 })
    expect(screen.getByRole('link')).toHaveTextContent(/^1 question waiting for you$/)
  })

  it('shows nothing when no question waits for the owner', () => {
    const { container } = renderBanner({ owner: 'slashome', anyOpen: true, tally: { waiting: 0, blocking: 0 }, outside: 0 })
    expect(container).toBeEmptyDOMElement()
  })

  it('tells how to declare the owner while open questions exist and nobody is declared', () => {
    renderBanner({ owner: null, anyOpen: true, tally: { waiting: 0, blocking: 0 }, outside: 0 })
    expect(screen.getByText('ariane config set owner <handle>')).toBeInTheDocument()
    expect(screen.queryByRole('link')).toBeNull()
  })

  it('shows nothing without an owner when no question is open', () => {
    const { container } = renderBanner({ owner: null, anyOpen: false, tally: { waiting: 0, blocking: 0 }, outside: 0 })
    expect(container).toBeEmptyDOMElement()
  })
})
