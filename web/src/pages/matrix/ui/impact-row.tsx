import { ItemCard } from '@/entities/item'
import { peopleOf, useNodes } from '@/entities/node'
import { cn } from '@/shared/lib'
import { Draggable, DropZone } from '@/shared/ui'
import { cellId, isQuickWin, type Matrix } from '../model/placement'

export function ImpactRow({ impact, matrix }: { impact: string; matrix: Matrix }) {
  const { data: nodes = [] } = useNodes()
  return (
    <>
      <div className="self-center text-right text-xs font-semibold tracking-wide text-muted-foreground uppercase">
        {impact}
      </div>
      {matrix.columns.map((column, index) => (
        <DropZone
          key={column.label}
          id={cellId(impact, index)}
          label={`impact ${impact}, ${column.label}`}
          className={cn(
            'flex min-h-28 flex-col gap-2 rounded-lg border border-border bg-muted/30 p-2',
            isQuickWin(matrix, impact, index) && 'border-green-500/50 bg-green-500/10',
          )}
        >
          {(matrix.cells.get(cellId(impact, index)) ?? []).map((item) => (
            <Draggable key={item.path} id={item.path}>
              <ItemCard item={item} showNode people={peopleOf(nodes, item.node)} />
            </Draggable>
          ))}
        </DropZone>
      ))}
    </>
  )
}
