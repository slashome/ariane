import type { Features, NodeSummary } from '@/shared/api'
import { defaultFeatures, featureOn, featureOrigin, isFeatureOn } from './features'

const off = (changes: Partial<Features>): Features => ({ ...defaultFeatures, ...changes })

const node = (path: string, features: Features): NodeSummary => ({ path, items: 0, workflow: [], features })

describe('the features of a node', () => {
  it('are on by default, but the personas of stories', () => {
    expect(isFeatureOn(undefined, 'epics')).toBe(true)
    expect(isFeatureOn(undefined, 'stories.personas')).toBe(false)
  })

  it('count a sub-feature on only when its feature is on', () => {
    expect(isFeatureOn(off({ 'stories.personas': true }), 'stories.personas')).toBe(true)
    expect(isFeatureOn(off({ stories: false, 'stories.personas': true }), 'stories.personas')).toBe(false)
  })

  it('read the chosen node, or any node when none is chosen', () => {
    const nodes = [node('a', off({ epics: false })), node('b', defaultFeatures)]
    expect(featureOn(nodes, 'a', 'epics')).toBe(false)
    expect(featureOn(nodes, 'b', 'epics')).toBe(true)
    expect(featureOn(nodes, null, 'epics')).toBe(true)
    expect(featureOn([node('a', off({ epics: false }))], null, 'epics')).toBe(false)
    expect(featureOn(undefined, 'a', 'questions')).toBe(true)
  })

  it('say where a value comes from', () => {
    expect(featureOrigin('a/b', 'a/b')).toEqual({ kind: 'own', label: 'own' })
    expect(featureOrigin('a/b', 'a')).toEqual({ kind: 'inherited', label: 'from a' })
    expect(featureOrigin('a/b', '')).toEqual({ kind: 'inherited', label: 'from the home node' })
    expect(featureOrigin('a/b', null)).toEqual({ kind: 'default', label: 'default' })
  })
})
