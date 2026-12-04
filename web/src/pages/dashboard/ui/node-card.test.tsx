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
})
