import { dependencyOrder, indexByReference, isClosed } from '@/entities/item'
import type { Item, UnmetReason } from '@/shared/api'

export interface WaitsFor {
  reference: string
  reason: UnmetReason
  item: Item | null
}

export interface StoryTask {
  task: Item
  waitsFor: WaitsFor[]
  ready: boolean
}

const neverMet: UnmetReason[] = ['dropped', 'missing', 'cycle']

export function isNeverMet(waitsFor: WaitsFor): boolean {
  return neverMet.includes(waitsFor.reason)
}

export function waitsForLabel(reason: UnmetReason): string {
  switch (reason) {
    case 'not_done':
      return 'Not done yet'
    case 'dropped':
      return 'Dropped: never met until the dependency is removed'
    case 'open_question':
      return 'Open question'
    case 'missing':
      return 'Points to no item'
    case 'cycle':
      return 'Caught in a dependency cycle'
    case 'release_not_delivered':
      return 'Release not delivered yet'
  }
}

export function storyTasks(children: Item[], items: Item[]): StoryTask[] {
  const byReference = indexByReference(items)
  return dependencyOrder(children).map((task) => {
    const waitsFor = (task.unmet ?? []).map((unmet) => ({ ...unmet, item: byReference.get(unmet.reference) ?? null }))
    return { task, waitsFor, ready: !isClosed(task.category) && task.ready === true && task.category !== 'blocked' }
  })
}
