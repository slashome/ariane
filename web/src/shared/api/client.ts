import type {
  DirectoryListing,
  FileRead,
  NodeRepositories,
  CalendarChange,
  CalendarOverview,
  CommitResult,
  EstimatesChange,
  EstimatesReport,
  Dashboard,
  DiscardResult,
  PullResult,
  FileDiff,
  Finding,
  Item,
  ItemDetail,
  ItemPatch,
  RankRequest,
  RankResult,
  Kind,
  NodeChange,
  NodeReport,
  NodeSummary,
  Repo,
  Schema,
  SearchHit,
  Directory,
  MondayUser,
  PersonChange,
  PersonaChange,
  PersonaDirectory,
  RightChange,
  RightDirectory,
  RoleChange,
  RoleDirectory,
  ProxyReport,
  Question,
  QuestionAnswerRequest,
  QuestionAnswerResult,
  RouteChange,
  RouteRemoval,
  RouteTable,
  ChangelogEntry,
  CloseRequest,
  ReleaseChange,
  ReleaseClosing,
  ReleaseList,
  Roadmap,
  Me,
  Settings,
  SyncReport,
  Theme,
  UnclaimRequest,
  UnclaimResult,
} from './types'

export class ApiError extends Error {
  constructor(
    readonly url: string,
    readonly status: number,
    readonly body: unknown = null,
  ) {
    super(messageOf(body) ?? `${url} answered ${status}`)
  }
}

function messageOf(body: unknown): string | null {
  if (typeof body === 'object' && body !== null && 'error' in body && typeof body.error === 'string') {
    return body.error
  }
  return null
}

async function readBody(response: Response): Promise<unknown> {
  const text = await response.text()
  if (text === '') {
    return null
  }
  try {
    return JSON.parse(text) as unknown
  } catch {
    return text
  }
}

async function request<T>(method: string, url: string, payload?: unknown): Promise<T> {
  const response = await fetch(url, {
    method,
    headers:
      payload === undefined
        ? { Accept: 'application/json' }
        : { Accept: 'application/json', 'Content-Type': 'application/json' },
    body: payload === undefined ? undefined : JSON.stringify(payload),
  })
  const body = await readBody(response)
  if (!response.ok) {
    throw new ApiError(url, response.status, body)
  }
  return body as T
}

export const fetchItems = () => request<Item[]>('GET', '/api/items')
export const fetchItemsWithBody = (kind: Kind) =>
  request<Item[]>('GET', `/api/items?${new URLSearchParams({ kind, body: '1' }).toString()}`)
export const fetchItem = (reference: string) =>
  request<ItemDetail>('GET', `/api/show?${new URLSearchParams({ ref: reference }).toString()}`)
export const fetchSearch = (q: string, archived: boolean) =>
  request<SearchHit[]>('GET', `/api/search?${new URLSearchParams(archived ? { q, archived: '1' } : { q }).toString()}`)
export const fetchDoctor = () => request<Finding[]>('GET', '/api/doctor')
export const fetchRepositories = (node: string) =>
  request<NodeRepositories>('GET', `/api/files/repositories?${new URLSearchParams({ node }).toString()}`)
export const fetchListing = (node: string, repository: string, path: string) =>
  request<DirectoryListing>('GET', `/api/files/list?${new URLSearchParams({ node, repository, path }).toString()}`)
export const fetchFile = (node: string, repository: string, path: string) =>
  request<FileRead>('GET', `/api/files/read?${new URLSearchParams({ node, repository, path }).toString()}`)
export const fetchQuestions = () => request<Question[]>('GET', '/api/questions')
export const answerQuestion = (answer: QuestionAnswerRequest) =>
  request<QuestionAnswerResult>('POST', '/api/questions/answer', answer)
export const fetchNodes = () => request<NodeSummary[]>('GET', '/api/nodes')
export const changeNode = (change: NodeChange) => request<NodeReport>('PATCH', '/api/nodes', change)
export const fetchSchema = () => request<Schema>('GET', '/api/schema')
export const fetchRepo = () => request<Repo>('GET', '/api/repo')
export const fetchDashboard = () => request<Dashboard>('GET', '/api/dashboard')
export const fetchRoadmap = (node: string) =>
  request<Roadmap>('GET', `/api/roadmap?${new URLSearchParams({ node }).toString()}`)
export const fetchDiff = (path: string) =>
  request<FileDiff>('GET', `/api/diff?${new URLSearchParams({ path }).toString()}`)

export const patchItem = (patch: ItemPatch) => request<Item>('PATCH', '/api/items', patch)
export const rankItem = (move: RankRequest) => request<RankResult>('POST', '/api/items/rank', move)
export const unclaimItem = (unclaim: UnclaimRequest) => request<UnclaimResult>('POST', '/api/items/unclaim', unclaim)
export const saveDashboard = (dashboard: Dashboard) => request<Dashboard>('PUT', '/api/dashboard', dashboard)
export const fetchPeople = () => request<Directory[]>('GET', '/api/people')
export const addPerson = (person: PersonChange) => request<Directory[]>('POST', '/api/people', person)
export const changePerson = (person: PersonChange) => request<Directory[]>('PATCH', '/api/people', person)
export const removePerson = (person: Pick<PersonChange, 'node' | 'handle'>) => request<Directory[]>('DELETE', '/api/people', person)
export const addRelease = (release: ReleaseChange) => request<ReleaseList>('POST', '/api/releases', release)
export const changeRelease = (release: ReleaseChange) => request<ReleaseList>('PATCH', '/api/releases', release)
export const removeRelease = (release: Pick<ReleaseChange, 'node' | 'name'>) =>
  request<ReleaseList>('DELETE', '/api/releases', release)
export const closeRelease = (close: CloseRequest) => request<ReleaseClosing>('POST', '/api/releases/close', close)
export const fetchChangelog = (node: string, name: string) =>
  request<ChangelogEntry>('GET', `/api/releases/changelog?${new URLSearchParams({ node, name }).toString()}`)
export const fetchPersonas = () => request<PersonaDirectory[]>('GET', '/api/personas')
export const addPersona = (persona: PersonaChange) => request<PersonaDirectory[]>('POST', '/api/personas', persona)
export const changePersona = (persona: PersonaChange) => request<PersonaDirectory[]>('PATCH', '/api/personas', persona)
export const removePersona = (persona: Pick<PersonaChange, 'node' | 'id'>) => request<PersonaDirectory[]>('DELETE', '/api/personas', persona)
export const fetchRoles = () => request<RoleDirectory[]>('GET', '/api/roles')
export const addRole = (role: RoleChange) => request<RoleDirectory[]>('POST', '/api/roles', role)
export const changeRole = (role: RoleChange) => request<RoleDirectory[]>('PATCH', '/api/roles', role)
export const removeRole = (role: Pick<RoleChange, 'node' | 'id'>) => request<RoleDirectory[]>('DELETE', '/api/roles', role)
export const fetchRights = () => request<RightDirectory[]>('GET', '/api/rights')
export const addRight = (right: RightChange) => request<RightDirectory[]>('POST', '/api/rights', right)
export const changeRight = (right: RightChange) => request<RightDirectory[]>('PATCH', '/api/rights', right)
export const removeRight = (right: Pick<RightChange, 'node' | 'id'>) => request<RightDirectory[]>('DELETE', '/api/rights', right)
export const findMondayUsers = (account: string, q: string) =>
  request<MondayUser[]>('GET', `/api/monday/users?${new URLSearchParams({ account, q }).toString()}`)
export const syncMonday = (path: string) => request<SyncReport>('POST', '/api/sync/monday', { path })
export const fetchMe = () => request<Me>('GET', '/api/me')
export const fetchSettings = () => request<Settings>('GET', '/api/settings')
export const saveTheme = (theme: Theme) => request<Settings>('PUT', '/api/settings/theme', theme)
export const commitChanges = (message: string) => request<CommitResult>('POST', '/api/commit', { message })
export const pushChanges = () => request<{ ok: boolean }>('POST', '/api/push', {})
export const pullChanges = () => request<PullResult>('POST', '/api/pull', {})
export const discardChanges = (paths?: string[]) =>
  request<DiscardResult>('POST', '/api/discard', paths === undefined ? {} : { paths })
export const fetchCalendar = () => request<CalendarOverview>('GET', '/api/calendar')
export const changeCalendar = (change: CalendarChange) => request<CalendarOverview>('PATCH', '/api/calendar', change)
export const removeCalendarNode = (node: string) => request<CalendarOverview>('DELETE', '/api/calendar', { node })
export const changeEstimates = (change: EstimatesChange) => request<EstimatesReport>('PATCH', '/api/estimates', change)
export const fetchProxy = () => request<ProxyReport>('GET', '/api/proxy')
export const setRoute = (route: RouteChange) => request<RouteTable>('PUT', '/api/proxy/routes', route)
export const removeRoute = (route: RouteRemoval) => request<RouteTable>('DELETE', '/api/proxy/routes', route)
