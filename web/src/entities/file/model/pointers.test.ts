import type { Pointer } from '@/shared/api'
import { describeResolution, formatSize, isTrouble, pointerFor, pointerPlace } from './pointers'

const found: Pointer = {
  target: 'docs/café/',
  path: 'docs/café',
  shortcut: true,
  resolution: { state: 'found', repository: 'hermes/express', branch: 'origin/main', kind: 'directory' },
}
const missing: Pointer = { target: 'docs/gone.md', path: 'docs/gone.md', shortcut: false, resolution: { state: 'missing', repositories: ['hermes/express'], branches: ['origin/main'] } }

describe('pointers', () => {
  it('match the link the renderer gives, percent-escapes decoded', () => {
    expect(pointerFor([found, missing], 'docs/caf%C3%A9/')).toBe(found)
    expect(pointerFor([found, missing], 'https://example.com')).toBeNull()
  })

  it('open the Files page on the repository they were found in', () => {
    expect(pointerPlace('hermes/express', found)).toEqual({ node: 'hermes/express', repository: 'hermes/express', path: 'docs/café' })
    expect(pointerPlace('hermes/express', missing)).toEqual({ node: 'hermes/express', repository: null, path: 'docs/gone.md' })
  })

  it('say where they lead and whether something is wrong', () => {
    expect(describeResolution(found.resolution)).toBe('hermes/express, origin/main')
    expect(describeResolution(missing.resolution)).toBe('Missing from hermes/express (origin/main)')
    expect(describeResolution({ ...found.resolution, missing_branch: 'develop' } as Pointer['resolution'])).toBe(
      'hermes/express, origin/main (develop not fetched)',
    )
    expect(isTrouble(missing.resolution)).toBe(true)
    expect(isTrouble({ state: 'unknown', without_clone: ['hermes/site'] })).toBe(false)
  })

  it('print sizes in bytes, kilobytes and megabytes', () => {
    expect(formatSize(12)).toBe('12 B')
    expect(formatSize(2048)).toBe('2.0 KB')
    expect(formatSize(3 * 1024 * 1024)).toBe('3.0 MB')
  })
})
