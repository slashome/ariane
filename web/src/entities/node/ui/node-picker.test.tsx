import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import type { NodeSummary } from '@/shared/api'
import { NodePicker } from './node-picker'

const nodes: NodeSummary[] = ['', 'hermes', 'hermes/agora', 'hermes/agora/stoa', 'hermes/courier', 'slashome', 'slashome/ariane'].map((path) => ({
  path,
  items: 0,
  workflow: [],
}))

const storageKey = 'ariane.node-picker.collapsed'

function Harness({ initial = null, allLabel }: { initial?: string | null; allLabel?: string }) {
  const [value, setValue] = useState<string | null>(initial)
  return (
    <>
      <NodePicker label="Node" nodes={nodes} value={value} onChange={setValue} allLabel={allLabel} counts={new Map([['hermes', 3]])} />
      <output aria-label="chosen">{value === null ? 'none' : value === '' ? 'home' : value}</output>
    </>
  )
}

async function openPicker() {
  await userEvent.click(screen.getByRole('button', { name: 'Node' }))
  return screen.findByRole('tree', { name: 'Node' })
}

function treeitem(name: string): HTMLElement {
  const found = screen.getAllByRole('treeitem').find((item) => item.textContent?.replace(/^[│├└─ ]*/, '').startsWith(`${name} (`))
  if (found === undefined) {
    throw new Error(`No tree item ${name}`)
  }
  return found
}

function shownRows(): string[] {
  return screen.getAllByRole('treeitem').map((item) => item.textContent ?? '')
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe('NodePicker', () => {
  it('opens with every level expanded, and offers no "All" entry unless asked', async () => {
    render(<Harness />)
    expect(screen.getByRole('button', { name: 'Node' })).toHaveTextContent('Choose a node…')
    await openPicker()
    expect(shownRows()).toEqual(['(home) (0)', 'hermes (3)', '├─ agora (0)', '│  └─ workspace (0)', '└─ courier (0)', 'slashome (0)', '└─ ariane (0)'])
  })

  it('collapses and expands a level with its chevron without choosing it, keeping the guides right', async () => {
    render(<Harness allLabel="All nodes" />)
    await openPicker()
    await userEvent.click(screen.getByRole('button', { name: 'Collapse hermes/agora' }))
    expect(shownRows()).toEqual(['All nodes', '(home) (0)', 'hermes (3)', '├─ agora (0)', '└─ courier (0)', 'slashome (0)', '└─ ariane (0)'])
    expect(treeitem('agora')).toHaveAttribute('aria-expanded', 'false')
    expect(screen.getByLabelText('chosen')).toHaveTextContent('none')
    await userEvent.click(screen.getByRole('button', { name: 'Collapse hermes' }))
    expect(shownRows()).toEqual(['All nodes', '(home) (0)', 'hermes (3)', 'slashome (0)', '└─ ariane (0)'])
    await userEvent.click(screen.getByRole('button', { name: 'Expand hermes' }))
    expect(shownRows()).toContain('├─ agora (0)')
    expect(shownRows()).not.toContain('│  └─ workspace (0)')
    expect(screen.getByRole('tree')).toBeInTheDocument()
  })

  it('chooses a node with a click on its name and closes', async () => {
    render(<Harness allLabel="All nodes" />)
    await openPicker()
    await userEvent.click(treeitem('courier'))
    expect(screen.getByLabelText('chosen')).toHaveTextContent('hermes/courier')
    expect(screen.queryByRole('tree')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Node' })).toHaveTextContent('hermes/courier')
  })

  it('moves, folds and chooses with the keyboard', async () => {
    render(<Harness initial="hermes" />)
    await openPicker()
    expect(treeitem('hermes')).toHaveFocus()
    await userEvent.keyboard('{ArrowLeft}')
    expect(shownRows()).toEqual(['(home) (0)', 'hermes (3)', 'slashome (0)', '└─ ariane (0)'])
    await userEvent.keyboard('{ArrowRight}')
    expect(shownRows()).toContain('└─ courier (0)')
    await userEvent.keyboard('{ArrowRight}')
    expect(treeitem('agora')).toHaveFocus()
    await userEvent.keyboard('{ArrowDown}{ArrowDown}')
    expect(treeitem('courier')).toHaveFocus()
    await userEvent.keyboard('{ArrowLeft}')
    expect(treeitem('hermes')).toHaveFocus()
    await userEvent.keyboard('{ArrowUp}{Enter}')
    expect(screen.getByLabelText('chosen')).toHaveTextContent('home')
    expect(screen.queryByRole('tree')).not.toBeInTheDocument()
  })

  it('remembers the folded levels for the next opening and the next picker', async () => {
    const { unmount } = render(<Harness />)
    await openPicker()
    await userEvent.click(screen.getByRole('button', { name: 'Collapse slashome' }))
    expect(JSON.parse(localStorage.getItem(storageKey) ?? '[]')).toEqual(['slashome'])
    unmount()
    render(<Harness />)
    await openPicker()
    expect(shownRows()).not.toContain('└─ ariane (0)')
    expect(treeitem('slashome')).toHaveAttribute('aria-expanded', 'false')
  })

  it('still folds in memory when the browser storage refuses to save', async () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('quota')
    })
    render(<Harness />)
    await openPicker()
    await userEvent.click(screen.getByRole('button', { name: 'Collapse hermes' }))
    expect(shownRows()).toEqual(['(home) (0)', 'hermes (3)', 'slashome (0)', '└─ ariane (0)'])
    await userEvent.click(screen.getByRole('button', { name: 'Expand hermes' }))
    expect(shownRows()).toContain('│  └─ workspace (0)')
  })

  it('opens the branch of the chosen node even when it was folded', async () => {
    localStorage.setItem(storageKey, JSON.stringify(['hermes', 'hermes/agora', 'slashome']))
    render(<Harness initial="hermes/agora/stoa" />)
    await openPicker()
    expect(shownRows()).toEqual(['(home) (0)', 'hermes (3)', '├─ agora (0)', '│  └─ workspace (0)', '└─ courier (0)', 'slashome (0)'])
    expect(treeitem('workspace')).toHaveFocus()
    expect(treeitem('workspace')).toHaveAttribute('aria-selected', 'true')
  })

  it('finds a folded node by typing its name and opens its ancestors', async () => {
    localStorage.setItem(storageKey, JSON.stringify(['hermes', 'hermes/agora']))
    render(<Harness />)
    await openPicker()
    await userEvent.keyboard('wor')
    expect(treeitem('workspace')).toHaveFocus()
    expect(shownRows()).toContain('├─ agora (0)')
    await userEvent.keyboard('{Enter}')
    expect(screen.getByLabelText('chosen')).toHaveTextContent('hermes/agora/stoa')
  })
})
