import { RolesPanel } from '@/features/edit-roles'
import { useItemFilters } from '@/features/filter-items'
import { displayNode } from '@/shared/lib'
import { PageHeader } from '@/shared/ui'

export function RolesPage() {
  const { filters } = useItemFilters()
  const node = filters.node
  return (
    <div className="flex flex-col gap-6 p-6">
      <PageHeader
        title="Roles and personas"
        description={
          node === null
            ? 'Who stories are written for: roles holding rights, and personas holding a role, declared on a node and shared by everything below it.'
            : `Who the stories of ${displayNode(node)} are written for: its roles with their rights, its personas with their role, and the stories naming each.`
        }
      />
      <RolesPanel node={node} />
    </div>
  )
}
