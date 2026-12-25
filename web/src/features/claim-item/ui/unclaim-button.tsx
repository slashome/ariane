import { Unlock } from 'lucide-react'
import { useState } from 'react'
import { holderOf, useUnclaimItem } from '@/entities/item'
import type { Item, Person } from '@/shared/api'
import { Button, ConfirmDialog } from '@/shared/ui'

export function UnclaimButton({ item, people }: { item: Item; people: Record<string, Person> }) {
  const unclaim = useUnclaimItem()
  const [asking, setAsking] = useState(false)
  if (item.claimed_by === null || item.archived) {
    return null
  }
  const holder = holderOf(item.claimed_by, people)
  const named = holder.label === holder.full ? holder.full : `${holder.label} (${holder.full})`
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setAsking(true)} disabled={unclaim.isPending}>
        <Unlock className="size-3.5" aria-hidden />
        Unclaim
      </Button>
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={`Unclaim ${item.reference ?? item.path}?`}
        description={
          <>
            It is held by <strong className="text-foreground">{named}</strong>
            {holder.agent ? ', an agent that may still be working on it' : ', who may still be working on it'}. Unclaiming removes the
            claim{item.category === 'in_progress' ? ', moves the task back to the first todo status' : ''}, and commits and pushes
            that one file to the content repository, as <code>ariane unclaim --force</code> does.
          </>
        }
        confirmLabel="Unclaim"
        pending={unclaim.isPending}
        onConfirm={() => {
          unclaim.mutate({ item, holder: item.claimed_by ?? '' })
          setAsking(false)
        }}
      />
    </>
  )
}
