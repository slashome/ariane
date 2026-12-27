import { describe, expect, it } from 'vitest'
import { changeScope } from './events'

describe('changeScope', () => {
  it('reads the scope of a changed event', () => {
    expect(changeScope('{"scope":"tree"}')).toBe('tree')
    expect(changeScope('{"scope":"proxy"}')).toBe('proxy')
    expect(changeScope('{"scope":"all"}')).toBe('all')
  })

  it('falls back to all when the scope cannot be read', () => {
    expect(changeScope('{"scope":"elsewhere"}')).toBe('all')
    expect(changeScope('{}')).toBe('all')
    expect(changeScope('not json')).toBe('all')
    expect(changeScope(undefined)).toBe('all')
  })
})
