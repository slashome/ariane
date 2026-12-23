import { render, screen } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { makeItem, type Pointer } from '@/shared/api'
import { ItemBody } from './item-body'

describe('ItemBody', () => {
  it('turns links to other items into routes and keeps external links outside', () => {
    const task = makeItem({ id: 'T1', path: 'tree/p/tasks/T1-a.md' })
    const story = makeItem({ id: 'S1', kind: 'story', path: 'tree/p/stories/S1-s.md' })
    const body = 'Part of [the story](../stories/S1-s.md), see [docs](https://example.com) and [gone](./T9.md).\n\n| a | b |\n|---|---|\n| 1 | 2 |\n'
    const router = createMemoryRouter([{ path: '*', element: <ItemBody item={task} body={body} items={[task, story]} /> }], {
      initialEntries: ['/tasks/p/T1?node=p&q=x'],
    })
    render(<RouterProvider router={router} />)
    expect(screen.getByRole('link', { name: 'the story' })).toHaveAttribute('href', '/stories/p/S1?node=p&q=x')
    expect(screen.getByRole('link', { name: 'docs' })).toHaveAttribute('target', '_blank')
    expect(screen.queryByRole('link', { name: 'gone' })).not.toBeInTheDocument()
    expect(screen.getByRole('table')).toBeInTheDocument()
  })

  it('opens the Files page on each pointer, shortcut references included, and marks a missing one', () => {
    const ressource = makeItem({ id: 'D1', kind: 'ressource', node: 'hermes/express', path: 'tree/hermes/express/ressources/D1-r.md' })
    const pointers: Pointer[] = [
      {
        target: 'docs/routes/',
        path: 'docs/routes',
        shortcut: true,
        resolution: { state: 'found', repository: 'hermes/express', branch: 'origin/main', kind: 'directory' },
      },
      { target: 'docs/gone.md', path: 'docs/gone.md', shortcut: false, resolution: { state: 'missing', repositories: ['hermes/express'], branches: ['origin/main'] } },
    ]
    const body = 'See [docs/routes/], [the old page](docs/gone.md) and `[docs/routes/]`.\n'
    const router = createMemoryRouter(
      [{ path: '*', element: <ItemBody item={ressource} body={body} items={[ressource]} pointers={pointers} /> }],
      { initialEntries: ['/ressources/hermes/express/D1'] },
    )
    render(<RouterProvider router={router} />)
    expect(screen.getByRole('link', { name: 'docs/routes/' })).toHaveAttribute(
      'href',
      '/files?node=hermes%2Fexpress&repository=hermes%2Fexpress&path=docs%2Froutes',
    )
    const missing = screen.getByRole('link', { name: 'the old page' })
    expect(missing).toHaveAttribute('href', '/files?node=hermes%2Fexpress&path=docs%2Fgone.md')
    expect(missing).toHaveAttribute('data-pointer', 'missing')
    expect(screen.getByText('[docs/routes/]', { selector: 'code' })).toBeInTheDocument()
  })
})
