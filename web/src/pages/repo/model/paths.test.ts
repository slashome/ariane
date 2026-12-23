import { ancestorsOf, chooseRepository, isMarkdown, linkedPath, nameOf, parentOf, readmeOf } from './paths'

describe('file paths', () => {
  it('list the directories leading to a path, itself included', () => {
    expect(ancestorsOf('docs/routes/north.md')).toEqual(['docs', 'docs/routes', 'docs/routes/north.md'])
    expect(ancestorsOf('')).toEqual([])
  })

  it('split a path into its parent and its name', () => {
    expect(parentOf('docs/routes/north.md')).toBe('docs/routes')
    expect(parentOf('README.md')).toBe('')
    expect(nameOf('docs/routes/north.md')).toBe('north.md')
  })

  it('tell Markdown files and readmes', () => {
    expect(isMarkdown('docs/a.MD')).toBe(true)
    expect(isMarkdown('src/main.rs')).toBe(false)
    expect(readmeOf(['src', 'README.md', 'notes.md'])).toBe('README.md')
    expect(readmeOf(['notes.md'])).toBeNull()
  })

  it('resolve a relative link of a document, never above the root', () => {
    expect(linkedPath('docs/routes/north.md', 'south.md')).toBe('docs/routes/south.md')
    expect(linkedPath('docs/routes/north.md', '../fleet.md#vans')).toBe('docs/fleet.md')
    expect(linkedPath('README.md', '../outside.md')).toBeNull()
    expect(linkedPath('README.md', 'https://example.com')).toBeNull()
    expect(linkedPath('README.md', '#top')).toBeNull()
  })

  it('choose the repository asked for, else the first one cloned here', () => {
    const repositories = [
      { repository: 'hermes/site', cloned: false, branch: null },
      { repository: 'hermes/express', cloned: true, branch: 'origin/main' },
    ]
    expect(chooseRepository(repositories, 'hermes/site')?.repository).toBe('hermes/site')
    expect(chooseRepository(repositories, null)?.repository).toBe('hermes/express')
    expect(chooseRepository([], null)).toBeNull()
  })
})
