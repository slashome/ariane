import { displayNode, isWithinNode, referenceNode, relativeReference } from './node-path'

describe('displayNode', () => {
  it('labels the home node and keeps any other path as is', () => {
    expect(displayNode('')).toBe('(home)')
    expect(displayNode('forge-app')).toBe('forge-app')
  })
})

describe('isWithinNode', () => {
  it('treats the home node as holding everything', () => {
    expect(isWithinNode('forge-app', '')).toBe(true)
    expect(isWithinNode('', '')).toBe(true)
  })

  it('matches a node and its descendants, not a sibling sharing its prefix', () => {
    expect(isWithinNode('forge-app', 'forge-app')).toBe(true)
    expect(isWithinNode('forge-app/forge', 'forge-app')).toBe(true)
    expect(isWithinNode('forge-apps/x', 'forge-app')).toBe(false)
  })
})

describe('referenceNode', () => {
  it('keeps everything before the id anchor', () => {
    expect(referenceNode('forge-app/forge#S002')).toBe('forge-app/forge')
    expect(referenceNode('forge-app#S002')).toBe('forge-app')
  })

  it('gives the home node for a reference with no node prefix', () => {
    expect(referenceNode('#S002')).toBe('')
  })
})

describe('relativeReference', () => {
  it('strips the current node, keeping the id anchor alone when the reference is its own', () => {
    expect(relativeReference('forge-app#S002', 'forge-app')).toBe('#S002')
  })

  it('strips the current node and its trailing slash for a reference below it', () => {
    expect(relativeReference('forge-app/forge#S002', 'forge-app')).toBe('forge#S002')
  })

  it('keeps a reference outside the current node full, mind the segment boundary', () => {
    expect(relativeReference('forge-apps/x#S1', 'forge-app')).toBe('forge-apps/x#S1')
  })

  it('keeps every reference full for the home node or no selected node', () => {
    expect(relativeReference('forge-app/forge#S002', '')).toBe('forge-app/forge#S002')
    expect(relativeReference('forge-app/forge#S002', null)).toBe('forge-app/forge#S002')
  })
})
