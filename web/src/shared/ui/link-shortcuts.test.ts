import { linkShortcuts, split } from './link-shortcuts'

describe('linkShortcuts', () => {
  it('turns a known shortcut reference into a link and leaves the rest as text', () => {
    expect(split('See [docs/routes/] and [x] or [docs/other/].', new Set(['docs/routes/']))).toEqual([
      { type: 'text', value: 'See ' },
      { type: 'link', url: 'docs/routes/', children: [{ type: 'text', value: 'docs/routes/' }] },
      { type: 'text', value: ' and [x] or [docs/other/].' },
    ])
  })

  it('never touches code or the text of an existing link', () => {
    const tree = {
      type: 'root',
      children: [
        { type: 'paragraph', children: [{ type: 'text', value: '[docs/a/]' }, { type: 'inlineCode', value: '[docs/a/]' }] },
        { type: 'link', url: 'x', children: [{ type: 'text', value: '[docs/a/]' }] },
        { type: 'code', value: '[docs/a/]' },
      ],
    }
    linkShortcuts(['docs/a/'])()(tree)
    expect(tree.children[0]?.children?.[0]).toEqual({ type: 'link', url: 'docs/a/', children: [{ type: 'text', value: 'docs/a/' }] })
    expect(tree.children[0]?.children?.[1]).toEqual({ type: 'inlineCode', value: '[docs/a/]' })
    expect(tree.children[1]?.children?.[0]).toEqual({ type: 'text', value: '[docs/a/]' })
  })
})
