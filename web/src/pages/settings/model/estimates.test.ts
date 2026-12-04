import { describe, expect, it } from 'vitest'
import type { Pricing } from '@/shared/api'
import { estimateEdit, nodeTomlPath, originOf, resetChange } from './estimates'

const pricing: Pricing = { '1': 2, '2': 4, '3': 12, '5': 24, '8': 48, '13': 80, default: 3, test_ratio: 0.25, tester: 'owner' }

describe('where an estimate comes from', () => {
  it('says own, the ancestor it is inherited from, or the default', () => {
    expect(originOf('hermes/lib', 'hermes/lib')).toEqual({ kind: 'own', label: 'own' })
    expect(originOf('hermes/lib', 'hermes')).toEqual({ kind: 'inherited', label: 'from hermes' })
    expect(originOf('hermes/lib', '')).toEqual({ kind: 'inherited', label: 'from (home)' })
    expect(originOf('hermes/lib', null)).toEqual({ kind: 'default', label: 'default' })
  })

  it('names the node.toml it writes', () => {
    expect(nodeTomlPath('daedalus/talos')).toBe('tree/daedalus/talos/node.toml')
    expect(nodeTomlPath('')).toBe('tree/node.toml')
  })
})

describe('an edited estimate', () => {
  it('writes one key of this node, typed', () => {
    expect(estimateEdit('p', '3', ' 10 ', pricing)).toEqual({ change: { node: 'p', estimates: { '3': 10 } } })
    expect(estimateEdit('p', 'test_ratio', '0', pricing)).toEqual({ change: { node: 'p', estimates: { test_ratio: 0 } } })
    expect(estimateEdit('p', 'default', '2', pricing)).toEqual({ change: { node: 'p', estimates: { default: 2 } } })
    expect(estimateEdit('p', 'tester', 'others', pricing)).toEqual({ change: { node: 'p', estimates: { tester: 'others' } } })
  })

  it('sends nothing for an unchanged value and refuses a wrong one', () => {
    expect(estimateEdit('p', '3', '12', pricing)).toBeNull()
    expect(estimateEdit('p', '3', '0', pricing)).toEqual({ error: 'Size 3 is a number of hours above zero' })
    expect(estimateEdit('p', 'test_ratio', '-1', pricing)).toEqual({ error: 'The test ratio is zero or above' })
    expect(estimateEdit('p', '8', 'many', pricing)).toEqual({ error: 'Size 8 is a number' })
    expect(estimateEdit('p', 'default', '4', pricing)).toMatchObject({ error: expect.stringContaining('1, 2, 3, 5, 8, 13') })
    expect(estimateEdit('p', 'default', '3', pricing)).toBeNull()
  })

  it('resets a key by removing it', () => {
    expect(resetChange('p', '8')).toEqual({ node: 'p', estimates: { '8': null } })
  })
})
