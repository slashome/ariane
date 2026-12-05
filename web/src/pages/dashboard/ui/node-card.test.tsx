import { cleanup, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { cardStats } from '../model/card-stats'
import { NodeCard } from './node-card'

const stats = cardStats([], [], 'hermes/lib')

afterEach(cleanup)

describe('NodeCard', () => {
  it('renders the node description as Markdown', () => {
    render(
      <MemoryRouter>
        <NodeCard path="hermes/lib" description={'Design system **flow**.\n\n- CI aligned on courier'} stats={stats} labels={(category) => category} />
      </MemoryRouter>,
    )
    expect(screen.getByText('flow').tagName).toBe('STRONG')
    expect(screen.getByText('CI aligned on courier').tagName).toBe('LI')
  })

  it('shows no About section without a description', () => {
    render(
      <MemoryRouter>
        <NodeCard path="hermes/lib" description={null} stats={stats} labels={(category) => category} />
      </MemoryRouter>,
    )
    expect(screen.queryByText('About')).toBeNull()
  })

  it('shows the questions waiting for the owner in the node, linked to them with the sub-nodes', () => {
    render(
      <MemoryRouter>
        <NodeCard path="hermes/lib" stats={stats} questions={{ waiting: 3, blocking: 0 }} labels={(category) => category} />
      </MemoryRouter>,
    )
    const badge = screen.getByRole('link', { name: '3 questions waiting for you' })
    expect(badge).toHaveAttribute('href', '/questions?node=hermes%2Flib&descendants=1&status=open&mine=1')
    expect(badge).toHaveTextContent(/^3$/)
    expect(badge).toHaveClass('text-violet-700')
  })

  it('turns the questions badge red and says how many block something', () => {
    render(
      <MemoryRouter>
        <NodeCard path="hermes/lib" stats={stats} questions={{ waiting: 3, blocking: 1 }} labels={(category) => category} />
      </MemoryRouter>,
    )
    const badge = screen.getByRole('link', { name: '3 questions waiting for you, 1 blocking' })
    expect(badge).toHaveTextContent('3· 1 blocking')
    expect(badge).toHaveClass('text-red-700')
  })

  it('shows no questions badge when none waits for the owner, or when the node has none to show', () => {
    render(
      <MemoryRouter>
        <NodeCard path="hermes/lib" stats={stats} questions={{ waiting: 0, blocking: 0 }} labels={(category) => category} />
        <NodeCard path="hermes/api" stats={stats} questions={null} labels={(category) => category} />
      </MemoryRouter>,
    )
    expect(screen.queryByRole('link', { name: /waiting for you/ })).toBeNull()
  })
})
