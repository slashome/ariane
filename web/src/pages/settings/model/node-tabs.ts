export const nodeTabs = [
  { value: 'general', label: 'General' },
  { value: 'sizes', label: 'Sizes' },
  { value: 'releases', label: 'Releases' },
  { value: 'people', label: 'People' },
  { value: 'roles', label: 'Roles' },
  { value: 'routes', label: 'Routes' },
  { value: 'workflow', label: 'Workflow' },
  { value: 'tracker', label: 'Tracker' },
  { value: 'fields', label: 'Fields' },
  { value: 'changelog', label: 'Changelog' },
] as const

export type NodeTab = (typeof nodeTabs)[number]['value']

export const tabParam = 'tab'

export function tabOf(value: string | null, rolesOn: boolean): NodeTab {
  const wanted = value === 'personas' ? 'roles' : value
  const found = nodeTabs.find((entry) => entry.value === wanted)
  if (found === undefined || (found.value === 'roles' && !rolesOn)) {
    return 'general'
  }
  return found.value
}
