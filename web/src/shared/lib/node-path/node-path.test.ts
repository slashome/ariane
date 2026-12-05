import { displayNode, isWithinNode, referenceNode, relativeReference } from './node-path'

describe('displayNode', () => {
  it('labels the home node and keeps any other path as is', () => {
    expect(displayNode('')).toBe('(home)')
    expect(displayNode('dreamcatchr-app')).toBe('dreamcatchr-app')
  })
})

describe('isWithinNode', () => {
  it('treats the home node as holding everything', () => {
    expect(isWithinNode('dreamcatchr-app', '')).toBe(true)
    expect(isWithinNode('', '')).toBe(true)
  })

  it('matches a node and its descendants, not a sibling sharing its prefix', () => {
    expect(isWithinNode('dreamcatchr-app', 'dreamcatchr-app')).toBe(true)
    expect(isWithinNode('dreamcatchr-app/dreamcatchr', 'dreamcatchr-app')).toBe(true)
    expect(isWithinNode('dreamcatchr-apps/x', 'dreamcatchr-app')).toBe(false)
  })
})

describe('referenceNode', () => {
  it('keeps everything before the id anchor', () => {
    expect(referenceNode('dreamcatchr-app/dreamcatchr#S002')).toBe('dreamcatchr-app/dreamcatchr')
    expect(referenceNode('dreamcatchr-app#S002')).toBe('dreamcatchr-app')
  })

  it('gives the home node for a reference with no node prefix', () => {
    expect(referenceNode('#S002')).toBe('')
  })
})

describe('relativeReference', () => {
  it('strips the current node, keeping the id anchor alone when the reference is its own', () => {
    expect(relativeReference('dreamcatchr-app#S002', 'dreamcatchr-app')).toBe('#S002')
  })

  it('strips the current node and its trailing slash for a reference below it', () => {
    expect(relativeReference('dreamcatchr-app/dreamcatchr#S002', 'dreamcatchr-app')).toBe('dreamcatchr#S002')
  })

  it('keeps a reference outside the current node full, mind the segment boundary', () => {
    expect(relativeReference('dreamcatchr-apps/x#S1', 'dreamcatchr-app')).toBe('dreamcatchr-apps/x#S1')
  })

  it('keeps every reference full for the home node or no selected node', () => {
    expect(relativeReference('dreamcatchr-app/dreamcatchr#S002', '')).toBe('dreamcatchr-app/dreamcatchr#S002')
    expect(relativeReference('dreamcatchr-app/dreamcatchr#S002', null)).toBe('dreamcatchr-app/dreamcatchr#S002')
  })
})
