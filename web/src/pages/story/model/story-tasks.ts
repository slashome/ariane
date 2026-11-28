import { blockersOf, dependencyOrder, indexByReference, isClosed, type Blockers } from '@/entities/item'
import type { Item } from '@/shared/api'

export interface StoryTask {
  task: Item
  blockers: Blockers
  ready: boolean
}

export function storyTasks(children: Item[], items: Item[]): StoryTask[] {
  const byReference = indexByReference(items)
  return dependencyOrder(children).map((task) => {
    const blockers = blockersOf(task, byReference)
    return { task, blockers, ready: !isClosed(task.category) && blockers.open.length === 0 && task.category !== 'blocked' }
  })
}
