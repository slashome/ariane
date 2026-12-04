import type { Pricing, SizeKey } from './types'

export const sizes = [1, 2, 3, 5, 8, 13] as const

export type Size = (typeof sizes)[number]

export function isSize(value: unknown): value is Size {
  return typeof value === 'number' && (sizes as readonly number[]).includes(value)
}

export function sizeKey(size: Size): SizeKey {
  return String(size) as SizeKey
}

export function hoursOfSize(pricing: Pricing, size: Size): number {
  return pricing[sizeKey(size)]
}
