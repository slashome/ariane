import type { Item } from '@/shared/api'
import { childrenOf, progressOf, type Progress } from './progress'

export interface EpicProgress {
  stories: Item[]
  tasks: Item[]
  storyProgress: Progress
  taskProgress: Progress
}

export function epicProgress(epic: Item, items: Item[]): EpicProgress {
  const stories = childrenOf(items, epic.reference).filter((item) => item.kind === 'story')
  const tasks = stories.flatMap((story) => childrenOf(items, story.reference))
  return { stories, tasks, storyProgress: progressOf(stories), taskProgress: progressOf(tasks) }
}
