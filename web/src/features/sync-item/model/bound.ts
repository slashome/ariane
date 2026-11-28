import type { Item } from '@/shared/api'

export function mondayLinks(item: Item): string[] {
  return item.external.filter((link) => link.startsWith('monday:'))
}
