import type { FeatureKey, NodeSummary } from '@/shared/api'

export const featureChoices = ['on', 'off', 'inherit'] as const

export type FeatureChoice = (typeof featureChoices)[number]

export function choiceOf(summary: NodeSummary, key: FeatureKey): FeatureChoice {
  if (summary.features_from?.[key] !== summary.path) {
    return 'inherit'
  }
  return summary.features?.[key] ? 'on' : 'off'
}

export function featureValue(choice: FeatureChoice): boolean | null {
  return choice === 'inherit' ? null : choice === 'on'
}
