import type { Kind } from '@/shared/api'

export const routes = {
  home: '/',
  tasks: '/tasks',
  taskList: '/tasks/list',
  kanban: '/tasks/kanban',
  matrix: '/tasks/matrix',
  backlog: '/tasks/backlog',
  roadmap: '/roadmap',
  gantt: '/roadmap/gantt',
  releases: '/roadmap/releases',
  epics: '/epics',
  stories: '/stories',
  roles: '/stories/roles',
  reflexions: '/reflexions',
  journal: '/reflexions/journal',
  questions: '/questions',
  ressources: '/ressources',
  health: '/health',
  repo: '/repo',
  files: '/files',
  proxy: '/proxy',
  settings: '/settings',
  displaySettings: '/settings/display',
  calendarSettings: '/settings/calendar',
  nodeSettings: '/settings/node',
  people: '/people',
} as const

const sections: Record<Kind, string> = {
  task: routes.tasks,
  epic: routes.epics,
  story: routes.stories,
  reflexion: routes.reflexions,
  question: routes.questions,
  ressource: routes.ressources,
  unknown: routes.tasks,
}

const homeSegment = '~'

export function sectionOf(kind: Kind): string {
  return sections[kind]
}

export function itemPath(kind: Kind, node: string, id: string): string {
  const segments = node === '' ? [homeSegment] : node.split('/')
  return [sections[kind], ...segments.map(encodeURIComponent), encodeURIComponent(id)].join('/')
}

export function referenceFromSplat(splat: string | undefined): string | null {
  const segments = (splat ?? '').split('/').filter((segment) => segment !== '').map(decodeURIComponent)
  if (segments.length < 2) {
    return null
  }
  const id = segments[segments.length - 1]
  const node = segments.slice(0, -1)
  const path = node.length === 1 && node[0] === homeSegment ? '' : node.join('/')
  return `${path}#${id}`
}

export interface FilesPlace {
  node: string
  repository?: string | null
  path?: string | null
}

export function filesSearch({ node, repository, path }: FilesPlace): string {
  const search = new URLSearchParams()
  if (node !== '') {
    search.set('node', node)
  }
  if (repository) {
    search.set('repository', repository)
  }
  if (path) {
    search.set('path', path)
  }
  const text = search.toString()
  return text === '' ? '' : `?${text}`
}
