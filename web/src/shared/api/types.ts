export type Category = 'backlog' | 'todo' | 'in_progress' | 'waiting' | 'blocked' | 'done' | 'dropped'

export type WaitingReason = 'review' | 'validation' | 'answer' | 'other'

export type Kind = 'task' | 'epic' | 'story' | 'reflexion' | 'ressource' | 'question' | 'unknown'

export type ReleaseSource = 'own' | 'story' | 'epic'

export interface EffectiveRelease {
  name: string
  source: ReleaseSource
  from: string | null
  position: number | null
  parking: boolean
}

export type EstimateBasis = 'size' | 'provisional' | 'default' | 'tasks'

export type Tester = 'owner' | 'others'

export interface Estimate {
  hours: number
  remaining_hours: number
  test_hours: number
  remaining_test_hours: number
  tester: Tester
  basis: EstimateBasis
  size: number | null
  parts: number
  guessed: number
}

export type SizeKey = '1' | '2' | '3' | '5' | '8' | '13'

export interface Pricing extends Record<SizeKey, number> {
  default: number
  test_ratio: number
  tester: Tester
}

export type UnmetReason = 'not_done' | 'dropped' | 'open_question' | 'missing' | 'cycle' | 'release_not_delivered'

export interface Unmet {
  reference: string
  reason: UnmetReason
}

export type Availability = 'closed' | 'claimed' | 'in_progress' | 'not_open' | 'not_ready' | 'concurrent' | 'available'

export type Overlap = 'zone' | 'pair'

export interface Concurrence {
  reference: string
  reason: Overlap
}

export interface Item {
  node: string
  id: string | null
  reference: string | null
  title: string | null
  kind: Kind
  archived: boolean
  status: string | null
  category: Category | null
  size: number | null
  estimate: Estimate | null
  impact: string | null
  priority: string | null
  rank: number | null
  created: string | null
  closed: string | null
  type: string | null
  roles: string[]
  personas: string[]
  release: string | null
  effective_release: EffectiveRelease | null
  parent: string | null
  epic: string | null
  depends_on: string[]
  external: string[]
  branches: string[]
  pull_requests: string[]
  waiting_for: string[]
  waiting_on: WaitingReason | null
  waiting_since: string | null
  claimed_by: string | null
  touches: string[]
  excludes: string[]
  history: string[]
  ready?: boolean
  unmet?: Unmet[]
  availability?: Availability
  concurrent_with?: Concurrence[]
  version: number | null
  path: string
  updated?: string | null
  closed_approx?: string | null
  body?: string
}

export interface SearchHit extends Item {
  field: 'reference' | 'title' | 'body'
  excerpt: string
  highlights: [number, number][]
}

export interface ConcurrentItem extends Item {
  reason: Overlap
}

export interface Relations {
  parent: Item | null
  children: Item[]
  depends_on: Item[]
  dependents: Item[]
  concurrent: ConcurrentItem[]
  unresolved: string[]
}

export interface QuestionOption {
  id: string
  label: string
  summary: string | null
}

export interface Question {
  node: string
  id: string | null
  reference: string | null
  title: string | null
  status: string | null
  asked_to: string[]
  asked_by: string | null
  created: string | null
  options: QuestionOption[]
  recommended: string | null
  answer: string | null
  answered: string | null
  outcome: string[]
  parent: string | null
  blocks: string[]
  refs: string[]
  path: string
}

export type QuestionGiven =
  | { kind: 'option'; id: string }
  | { kind: 'text'; text: string }
  | { kind: 'other'; id: string; label: string }
  | { kind: 'drop' }

export interface QuestionAnswerRequest {
  reference: string
  given: QuestionGiven
  reason?: string | null
  outcome?: string[]
  tasks?: string[]
}

export interface CreatedTask {
  id: string
  title: string
}

export interface QuestionAnswerResult {
  question: Question
  created: CreatedTask[]
}

export interface ItemDetail extends Item {
  header: Record<string, unknown> | null
  body: string
  relations: Relations
  pointers?: Pointer[]
}

export type FileKind = 'file' | 'directory' | 'link' | 'submodule'

export type PointerResolution =
  | { state: 'found'; repository: string; branch: string; kind: FileKind; missing_branch?: string }
  | { state: 'ambiguous'; repositories: string[] }
  | { state: 'missing'; repositories: string[]; branches: string[] }
  | { state: 'unknown'; without_clone: string[] }
  | { state: 'no_repository' }

export interface Pointer {
  target: string
  path: string
  shortcut: boolean
  resolution: PointerResolution
}

export interface HostRepository {
  repository: string
  cloned: boolean
  branch: string | null
  missing_branch?: string | null
}

export interface NodeRepositories {
  node: string
  from: string | null
  repositories: HostRepository[]
}

export interface FileEntry {
  name: string
  path: string
  kind: FileKind
  size: number | null
}

export interface DirectoryListing {
  repository: string
  branch: string
  missing_branch?: string | null
  path: string
  entries: FileEntry[]
}

export type FileContent =
  | { kind: 'text'; text: string; size: number }
  | { kind: 'binary'; size: number }
  | { kind: 'too_large'; size: number }
  | { kind: 'link'; target: string }
  | { kind: 'submodule' }

export interface FileRead {
  repository: string
  branch: string
  missing_branch?: string | null
  path: string
  content: FileContent
}

export type Severity = 'error' | 'warning'

export type Remedy = { kind: 'command'; command: string } | { kind: 'human'; resolutions: string[] }

export interface Finding {
  check: string
  severity: Severity
  node: string | null
  path: string | null
  message: string
  remedy: Remedy
}

export type WorkflowStage = 'testing'

export interface WorkflowStatus {
  id: string
  label: string
  category: Category
  stage?: WorkflowStage
}

export interface Tracker {
  kind?: string
  account?: string
  board?: number | string
  [key: string]: unknown
}

export interface Person {
  name: string
  [tracker: string]: unknown
}

export interface Persona {
  name: string
  description?: string
  role?: string
}

export interface Role {
  name: string
  description?: string
  rights?: string[]
}

export interface Right {
  name: string
  description?: string
}

export interface Release {
  name: string
  parking: boolean
  target: string | null
  closed?: string | null
  depends_on?: string[]
}

export type ReleasePlace = 'before' | 'after' | 'top' | 'bottom'

export interface ReleaseChange {
  node: string
  name: string
  place?: ReleasePlace
  other?: string
  parking?: boolean
  target?: string | null
  depends_on?: string[]
  rename_to?: string
}

export interface ReleaseList {
  node: string
  releases_from: string | null
  releases: Release[]
  rewritten: string[]
}

export type ChangelogLanguage = 'en' | 'fr'

export type ChangelogAudience = 'po' | 'designer' | 'user'

export interface ChangelogSettings {
  language: ChangelogLanguage
  audience: ChangelogAudience | null
}

export interface ChangelogChange {
  reference: string
  id: string
  title: string
  archived: boolean
}

export interface ChangelogLine {
  subject: string
  subject_reference: string
  changes: ChangelogChange[]
}

export interface ChangelogSection {
  kind: 'added' | 'fixed' | 'removed'
  heading: string
  lines: ChangelogLine[]
}

export interface ChangelogEntry {
  node: string
  release: string
  language: ChangelogLanguage
  sections: ChangelogSection[]
  markdown: string
}

export interface CloseRequest {
  node: string
  name: string
  carry_over: boolean
  dry_run: boolean
}

export interface ClosingWork {
  reference: string
  id: string
  kind: Kind
  title: string
  status: string | null
}

export interface ClosingArchived extends ClosingWork {
  from: string
  to: string
  references: number
  files: number
  mentioned: string[]
}

export interface ClosingKept extends ClosingWork {
  reason: string
}

export interface ReleaseClosing {
  node: string
  release: string
  closed: string
  dry_run: boolean
  open: ClosingWork[]
  carry_over: boolean
  carry_to: string | null
  blocked: boolean
  archived: ClosingArchived[]
  kept: ClosingKept[]
  changelog: ChangelogEntry
}

export type EstimateKey = keyof Pricing

export type EstimateSources = Record<EstimateKey, string | null>

export interface EstimatesChange {
  node: string
  estimates: Partial<Record<EstimateKey, number | string | null>>
}

export interface EstimatesReport {
  node: string
  estimates: Pricing
  estimates_from: EstimateSources
}

export interface CalendarBlock {
  days: string
  weekdays: string[]
  from: string
  to: string
  hours: number
}

export interface DaysOff {
  from: string
  to: string
}

export interface CalendarBusy {
  days: string
  weekdays: string[]
  from: string
  to: string
  label: string | null
  every: number
  since: string | null
  hours: number
}

export interface NodeCalendar {
  focus: number
  blocks: CalendarBlock[]
  days_off: DaysOff[]
}

export interface Calendar {
  version: number
  timezone: string
  days_off: DaysOff[]
  busy: CalendarBusy[]
  nodes: Record<string, NodeCalendar>
}

export type CalendarProblemKind = 'invalid' | 'overlap' | 'unknown_node' | 'unused'

export interface CalendarProblem {
  kind: CalendarProblemKind
  node: string | null
  other?: string
  block?: number
  other_block?: number
  message: string
}

export interface CalendarOverview {
  file: string
  present: boolean
  calendar: Calendar | null
  problems: CalendarProblem[]
}

export interface BlockSpec {
  days: string
  from: string
  to: string
}

export interface BusySpec {
  days: string
  from: string
  to: string
  label?: string
  every?: number
  since?: string
}

export interface NodeCalendarChange {
  node: string
  blocks?: BlockSpec[]
  focus?: number | null
  days_off?: string[]
}

export interface GlobalCalendarChange {
  timezone?: string
  days_off?: string[]
  busy?: BusySpec[]
}

export type CalendarChange = NodeCalendarChange | GlobalCalendarChange

export interface CalendarRefusal {
  error: string
  problems?: CalendarProblem[]
}

export type FeatureKey = 'epics' | 'stories' | 'stories.roles' | 'stories.personas' | 'questions' | 'reflexions' | 'ressources'

export type Features = Record<FeatureKey, boolean>

export type FeatureSources = Record<FeatureKey, string | null>

export interface FieldDeclaration {
  type: string
  values: string[]
  required: boolean
}

export interface NodeChange {
  node: string
  description?: string | null
  features?: Partial<Record<FeatureKey, boolean | null>>
}

export interface NodeReport {
  node: string
  description: string | null
  features: Features
  features_from: FeatureSources
  inherited: {
    workflow_from: string | null
    releases_from: string | null
    tracker_from: string | null
    estimates_from: EstimateSources
    people_from: Record<string, string>
    rights_from: Record<string, string>
    roles_from: Record<string, string>
    personas_from: Record<string, string>
  }
}

export interface NodeSummary {
  path: string
  description?: string | null
  items: number
  features?: Features
  features_from?: FeatureSources
  fields?: Record<string, FieldDeclaration>
  workflow: WorkflowStatus[]
  workflow_from?: string | null
  releases?: Release[] | null
  releases_from?: string | null
  estimates?: Pricing
  estimates_from?: EstimateSources
  changelog?: ChangelogSettings
  people?: Record<string, Person>
  people_from?: Record<string, string>
  rights?: Record<string, Right>
  rights_from?: Record<string, string>
  roles?: Record<string, Role>
  roles_from?: Record<string, string>
  personas?: Record<string, Persona>
  personas_from?: Record<string, string>
  tracker_from?: string | null
  tracker?: Tracker | null
  last_change?: string | null
  matrix?: MatrixColumns
}

export interface MatrixColumn {
  label: string
  weeks: number | null
  hours: number | null
}

export interface MatrixColumns {
  carrier: string | null
  week_hours: number
  quick_win_columns: number
  columns: MatrixColumn[]
}

export interface SchemaKey {
  name: string
  type: string
  values?: (string | number)[]
}

export interface Schema {
  version: number
  categories: { id: Category; label: string }[]
  id_prefixes: Record<Kind, string>
  keys: SchemaKey[]
  reflexion_statuses: string[]
}

export interface UncommittedFile {
  code: string
  path: string
}

export interface Repo {
  root: string
  branch: string | null
  ahead: number
  uncommitted: UncommittedFile[]
}

export type EditableField =
  | 'body'
  | 'status'
  | 'size'
  | 'impact'
  | 'priority'
  | 'release'
  | 'waiting_for'
  | 'waiting_on'
  | 'waiting_since'

export type FieldValue = string | number | string[] | null

export interface FieldChange {
  from: FieldValue
  to: FieldValue
}

export type ItemChanges = Partial<Record<EditableField, FieldChange>>

export type DropAnswer = 'remove' | 'drop' | 'keep'

export interface DropAnswers {
  all?: DropAnswer
  each?: Record<string, DropAnswer>
}

export interface Dependent {
  reference: string
  title: string | null
  status: string | null
  depends_on: string
  inherited_by: string[]
}

export interface ItemPatch {
  path: string
  changes: ItemChanges
  dependents?: DropAnswers
}

export interface UnclaimRequest {
  path: string
  from: string
}

export interface UnclaimResult {
  unclaimed: Item | null
  held_by: string
  items: Item[]
}

export type Place = 'before' | 'after' | 'top' | 'bottom' | 'clear'

export interface RankRequest {
  path: string
  place: Place
  other?: string
  seen: Record<string, number | null>
  status?: FieldChange
  dependents?: DropAnswers
}

export interface RankResult {
  items: Item[]
}

export interface PersonEntry {
  handle: string
  name: string
  monday: number | null
  awaited_by: string[]
  holds: string[]
}

export interface Directory {
  node: string
  tracker: string | null
  account: string | null
  people: PersonEntry[]
}

export interface PersonaEntry {
  id: string
  name: string
  description?: string
  role: string | null
  used_by: string[]
}

export interface PersonaDirectory {
  node: string
  personas: PersonaEntry[]
}

export interface PersonaChange {
  node: string
  id: string
  name?: string
  description?: string
  role?: string
  rename_to?: string
}

export interface RoleEntry {
  id: string
  name: string
  description?: string
  rights: string[]
  personas: string[]
  used_by: string[]
}

export interface RoleDirectory {
  node: string
  roles: RoleEntry[]
}

export interface RoleChange {
  node: string
  id: string
  name?: string
  description?: string
  rights?: string[]
  rename_to?: string
}

export interface RightEntry {
  id: string
  name: string
  description?: string
  roles: string[]
}

export interface RightDirectory {
  node: string
  rights: RightEntry[]
}

export interface RightChange {
  node: string
  id: string
  name?: string
  description?: string
  rename_to?: string
}

export interface PersonChange {
  node: string
  handle: string
  name?: string
  monday?: number | null
  rename_to?: string
}

export interface MondayUser {
  id: number
  name: string
  email: string | null
}

export type SyncAction =
  | { action: 'in_step'; label: string }
  | { action: 'push'; from: string | null; to: string; mention: [string, number][] }
  | { action: 'conflict'; monday: string | null; last: string | null }
  | { action: 'refused'; reason: string }

export type SyncStep = { item: string; ticket: number; category: Category } & SyncAction

export interface SyncReport {
  applied: boolean
  steps: SyncStep[]
}

export interface Dashboard {
  pinned: string[]
}

export interface Theme {
  primary: string
  secondary: string
}

export interface Me {
  owner: string | null
}

export interface Settings {
  version: number
  theme: Theme
  dashboard: Dashboard
}

export interface CommitResult {
  commit: string
}

export interface PullResult {
  pulled: number
}

export interface DiscardResult {
  discarded: string[]
}

export interface FileDiff {
  path: string
  diff: string
}

export interface ProxyCheck {
  ok: boolean
  what: string
  hint: string
}

export interface ProxyRoute {
  host: string
  port: number
  node: string | null
  declared: boolean
  listening: boolean
}

export interface ProxyReport {
  ok: boolean
  proxy_port: number
  server_port: number
  checks: ProxyCheck[]
  routes: ProxyRoute[]
  problems: string[]
}

export interface RouteTable {
  routes: { host: string; port: number; node: string | null }[]
  problems: string[]
}

export interface RouteChange {
  node: string
  host: string
  port: number
  replaces?: string
}

export interface RouteRemoval {
  node: string
  host: string
}

export interface Moment {
  hours: number
  at: string | null
}

export interface Span {
  start: Moment
  end: Moment
}

export interface DateRange {
  from: string
  to: string
}

export interface ClosedDate {
  date: string
  approximate: boolean
}

export interface ForecastSummary {
  hours: number
  test_hours: number
  span: Span | null
  closed: DateRange | null
  done: number
  open: number
}

export type WorkStage = 'open' | 'in_progress' | 'testing' | 'waiting' | 'done'

export type SegmentPhase = 'work' | 'test'

export interface Segment {
  phase: SegmentPhase
  start: Moment
  end: Moment
}

export interface WorkPlan {
  reference: string
  node: string
  kind: Kind
  title: string
  stage: WorkStage
  worker: string
  hours: number
  test_hours: number
  tester: Tester
  basis: EstimateBasis
  target: string | null
  sequence: number | null
  start: Moment | null
  end: Moment | null
  delivered: Moment | null
  segments: Segment[]
  validation: Span | null
  closed: ClosedDate | null
}

export interface StoryPlan extends ForecastSummary {
  reference: string | null
  title: string | null
  target: string | null
  work: WorkPlan[]
}

export interface EpicPlan extends ForecastSummary {
  reference: string | null
  title: string | null
  target: string | null
  stories: StoryPlan[]
}

export interface ReleasePlan extends ForecastSummary {
  name: string
  declared_by: string
  target: string | null
  closed_on?: string | null
  depends_on?: string[]
  epics: EpicPlan[]
}

export type UnscheduledReason =
  | 'parking'
  | 'closed_release'
  | 'no_release'
  | 'undeclared_release'
  | 'cycle'
  | 'blocked_by_cycle'
  | 'open_question'
  | 'dropped_dependency'

export interface Unscheduled {
  reference: string
  node: string
  kind: Kind
  title: string
  reason: UnscheduledReason
  release: string | null
}

export type ForecastWarningKind =
  | 'unsized'
  | 'provisional'
  | 'without_story'
  | 'without_epic'
  | 'without_release'
  | 'undeclared_release'
  | 'missed_target'
  | 'contradictory_target'
  | 'dependency_cycle'
  | 'unscheduled_dependency'
  | 'started_out_of_order'
  | 'depends_on_later_release'

export interface FlaggedItem {
  reference: string
  detail: string | null
}

export interface ForecastWarning {
  kind: ForecastWarningKind
  count: number
  items: FlaggedItem[]
}

export interface Roadmap {
  node: string
  carrier: string | null
  timezone: string | null
  now: string
  dated: boolean
  hours: number
  test_hours: number
  releases: ReleasePlan[]
  unscheduled: Unscheduled[]
  warnings: ForecastWarning[]
}
