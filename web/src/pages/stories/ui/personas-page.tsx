import { useItemFilters } from '@/features/filter-items'
import { PersonasPanel } from '@/features/edit-personas'
import { displayNode } from '@/shared/lib'
import { PageHeader } from '@/shared/ui'

export function PersonasPage() {
  const { filters } = useItemFilters()
  const node = filters.node
  return (
    <div className="flex flex-col gap-6 p-6">
      <PageHeader
        title="Personas"
        description={
          node === null
            ? 'Whom stories are written for, declared on a node and shared by everything below it.'
            : `Whom the stories of ${displayNode(node)} are written for, and the stories written for each.`
        }
      />
      <PersonasPanel node={node} />
    </div>
  )
}
