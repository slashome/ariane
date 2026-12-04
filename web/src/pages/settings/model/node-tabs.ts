export const nodeTabs = [
  { value: 'general', label: 'General' },
  { value: 'sizes', label: 'Sizes' },
  { value: 'releases', label: 'Releases' },
  { value: 'people', label: 'People' },
  { value: 'personas', label: 'Personas' },
  { value: 'routes', label: 'Routes' },
  { value: 'workflow', label: 'Workflow' },
  { value: 'tracker', label: 'Tracker' },
  { value: 'fields', label: 'Fields' },
  { value: 'changelog', label: 'Changelog' },
] as const

export type NodeTab = (typeof nodeTabs)[number]['value']

export const tabParam = 'tab'

export function tabOf(value: string | null, personasOn: boolean): NodeTab {
  const found = nodeTabs.find((entry) => entry.value === value)
  if (found === undefined || (found.value === 'personas' && !personasOn)) {
    return 'general'
  }
  return found.value
}
