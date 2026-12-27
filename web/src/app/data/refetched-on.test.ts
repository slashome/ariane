import { describe, expect, it } from 'vitest'
import { queryKeys } from '@/shared/api'
import { refetchedOn } from './refetched-on'

describe('refetchedOn', () => {
  it('refetches only the proxy checks on a proxy change', () => {
    expect(refetchedOn('proxy', queryKeys.proxy)).toBe(true)
    expect(refetchedOn('proxy', queryKeys.items)).toBe(false)
    expect(refetchedOn('proxy', queryKeys.schema)).toBe(false)
  })

  it('refetches everything read from the content on a tree change, but the schema and the proxy checks', () => {
    expect(refetchedOn('tree', queryKeys.items)).toBe(true)
    expect(refetchedOn('tree', queryKeys.roadmap('slashome/ariane'))).toBe(true)
    expect(refetchedOn('tree', queryKeys.schema)).toBe(false)
    expect(refetchedOn('tree', queryKeys.proxy)).toBe(false)
  })

  it('refetches everything but the schema when the stream missed changes', () => {
    expect(refetchedOn('all', queryKeys.items)).toBe(true)
    expect(refetchedOn('all', queryKeys.proxy)).toBe(true)
    expect(refetchedOn('all', queryKeys.schema)).toBe(false)
  })
})
