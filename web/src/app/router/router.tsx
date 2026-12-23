import { createBrowserRouter, Navigate, useLocation, type RouteObject } from 'react-router'
import { BacklogPage } from '@/pages/backlog'
import { DashboardPage } from '@/pages/dashboard'
import { EpicPage } from '@/pages/epic'
import { EpicsPage } from '@/pages/epics'
import { HealthPage } from '@/pages/health'
import { ItemPage } from '@/pages/item'
import { KanbanPage } from '@/pages/kanban'
import { MatrixPage } from '@/pages/matrix'
import { JournalPage, ReflexionsPage } from '@/pages/reflexions'
import { PeoplePage } from '@/pages/people'
import { QuestionPage } from '@/pages/question'
import { QuestionsPage } from '@/pages/questions'
import { ProxyPage } from '@/pages/proxy'
import { FilesPage, RepoPage } from '@/pages/repo'
import { GanttPage, ReleasesPage } from '@/pages/roadmap'
import { RessourcesPage } from '@/pages/ressources'
import { CalendarSettingsPage, DisplaySettingsPage, NodeSettingsPage } from '@/pages/settings'
import { RolesPage, StoriesPage } from '@/pages/stories'
import { StoryPage } from '@/pages/story'
import { TasksPage } from '@/pages/tasks'
import { routes } from '@/shared/config'
import { AppLayout } from '../layout/app-layout'

function MovedKeepingSearch({ to }: { to: string }) {
  const { search } = useLocation()
  return <Navigate to={{ pathname: to, search }} replace />
}

export const routeTree: RouteObject[] = [
  {
    element: <AppLayout />,
    children: [
      { index: true, element: <DashboardPage /> },
      { path: 'dashboard', element: <MovedKeepingSearch to={routes.home} /> },
      { path: 'kanban', element: <MovedKeepingSearch to={routes.kanban} /> },
      { path: 'matrix', element: <MovedKeepingSearch to={routes.matrix} /> },
      { path: 'tasks', element: <MovedKeepingSearch to={routes.taskList} /> },
      { path: 'tasks/list', element: <TasksPage /> },
      { path: 'tasks/kanban', element: <KanbanPage /> },
      { path: 'tasks/matrix', element: <MatrixPage /> },
      { path: 'tasks/backlog', element: <BacklogPage /> },
      { path: 'tasks/*', element: <ItemPage sectionLabel="Tasks" /> },
      { path: 'roadmap', element: <MovedKeepingSearch to={routes.gantt} /> },
      { path: 'roadmap/gantt', element: <GanttPage /> },
      { path: 'roadmap/releases', element: <ReleasesPage /> },
      { path: 'roadmap/settings', element: <MovedKeepingSearch to={routes.calendarSettings} /> },
      { path: 'epics', element: <EpicsPage /> },
      { path: 'epics/*', element: <EpicPage /> },
      { path: 'stories', element: <StoriesPage /> },
      { path: 'stories/roles', element: <RolesPage /> },
      { path: 'stories/personas', element: <MovedKeepingSearch to={routes.roles} /> },
      { path: 'stories/*', element: <StoryPage /> },
      { path: 'reflexions', element: <ReflexionsPage /> },
      { path: 'reflexions/journal', element: <JournalPage /> },
      { path: 'reflexions/*', element: <ItemPage sectionLabel="Reflexions" /> },
      { path: 'questions', element: <QuestionsPage /> },
      { path: 'questions/*', element: <QuestionPage /> },
      { path: 'ressources', element: <RessourcesPage /> },
      { path: 'ressources/*', element: <ItemPage sectionLabel="Ressources" /> },
      { path: 'health', element: <HealthPage /> },
      { path: 'repo', element: <RepoPage /> },
      { path: 'files', element: <FilesPage /> },
      { path: 'proxy', element: <ProxyPage /> },
      { path: 'settings', element: <MovedKeepingSearch to={routes.displaySettings} /> },
      { path: 'settings/display', element: <DisplaySettingsPage /> },
      { path: 'settings/calendar', element: <CalendarSettingsPage /> },
      { path: 'settings/node', element: <NodeSettingsPage /> },
      { path: 'people', element: <PeoplePage /> },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
]

export const router = createBrowserRouter(routeTree)
