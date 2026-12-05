import type { FeatureKey, Features, NodeSummary } from '@/shared/api'

export const featureKeys: readonly FeatureKey[] = ['epics', 'stories', 'stories.roles', 'stories.personas', 'questions', 'reflexions', 'ressources']

export const featureLabels: Record<FeatureKey, string> = {
  epics: 'Epics',
  stories: 'Stories',
  'stories.roles': 'Roles of stories',
  'stories.personas': 'Personas of stories',
  questions: 'Questions',
  reflexions: 'Reflexions',
  ressources: 'Ressources',
}

export const defaultFeatures: Features = {
  epics: true,
  stories: true,
  'stories.roles': false,
  'stories.personas': false,
  questions: true,
  reflexions: true,
  ressources: true,
}

export const featureParents: Partial<Record<FeatureKey, FeatureKey>> = { 'stories.roles': 'stories', 'stories.personas': 'stories.roles' }

export function isFeatureOn(features: Features | undefined, key: FeatureKey): boolean {
  const values = features ?? defaultFeatures
  const parent = featureParents[key]
  return values[key] && (parent === undefined || isFeatureOn(values, parent))
}

export function decidingOff(features: Features | undefined, key: FeatureKey): FeatureKey {
  const values = features ?? defaultFeatures
  let deciding = key
  for (let current: FeatureKey | undefined = key; current !== undefined; current = featureParents[current]) {
    if (!values[current]) {
      deciding = current
    }
  }
  return deciding
}

export function featureOn(nodes: NodeSummary[] | undefined, path: string | null, key: FeatureKey): boolean {
  if (nodes === undefined || nodes.length === 0) {
    return isFeatureOn(undefined, key)
  }
  if (path === null) {
    return nodes.some((node) => isFeatureOn(node.features, key))
  }
  const node = nodes.find((entry) => entry.path === path)
  return isFeatureOn(node?.features, key)
}

export type FeatureOrigin = { kind: 'own' | 'inherited' | 'default'; label: string }

export function featureOrigin(node: string, from: string | null | undefined): FeatureOrigin {
  if (from === null || from === undefined) {
    return { kind: 'default', label: 'default' }
  }
  if (from === node) {
    return { kind: 'own', label: 'own' }
  }
  return { kind: 'inherited', label: from === '' ? 'from the home node' : `from ${from}` }
}
