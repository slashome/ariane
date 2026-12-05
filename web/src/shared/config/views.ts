import { routes } from './routes'

export const views: { path: string; title: string; keywords: string[] }[] = [
  { path: routes.home, title: 'Dashboard', keywords: ['home'] },
  { path: routes.taskList, title: 'Tasks', keywords: ['list', 'table'] },
  { path: routes.kanban, title: 'Kanban', keywords: ['board', 'tasks'] },
  { path: routes.matrix, title: 'Size × impact', keywords: ['matrix', 'estimate', 'tasks'] },
  { path: routes.backlog, title: 'Backlog', keywords: ['triage', 'tasks'] },
  { path: routes.gantt, title: 'Gantt', keywords: ['roadmap', 'releases', 'forecast', 'timeline'] },
  { path: routes.releases, title: 'Releases', keywords: ['roadmap', 'plan', 'versions', 'board'] },
  { path: routes.stories, title: 'Stories', keywords: [] },
  { path: routes.roles, title: 'Roles and personas', keywords: ['stories', 'users', 'personas', 'rights', 'permissions'] },
  { path: routes.reflexions, title: 'Reflexions', keywords: ['board'] },
  { path: routes.journal, title: 'Journal', keywords: ['reflexions', 'settled'] },
  { path: routes.questions, title: 'Questions', keywords: ['decisions', 'answers', 'waiting'] },
  { path: routes.ressources, title: 'Ressources', keywords: ['library', 'links'] },
  { path: routes.people, title: 'People', keywords: ['directory', 'waiting'] },
  { path: routes.health, title: 'Health', keywords: ['doctor', 'findings'] },
  { path: routes.repo, title: 'Repository', keywords: ['git', 'commit', 'diff'] },
  { path: routes.proxy, title: 'Proxy', keywords: ['hosts', 'local', 'names', 'routes', 'front door'] },
  { path: routes.displaySettings, title: 'Display settings', keywords: ['theme', 'colors', 'pins'] },
  { path: routes.calendarSettings, title: 'Calendar', keywords: ['settings', 'hours', 'blocks', 'busy', 'days off', 'focus'] },
  { path: routes.nodeSettings, title: 'Node settings', keywords: ['features', 'description', 'sizes', 'estimates', 'releases', 'people', 'roles', 'rights', 'personas', 'routes', 'workflow'] },
]
