import {
  closestCorners,
  DndContext,
  DragOverlay,
  KeyboardCode,
  KeyboardSensor,
  PointerSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
  type CollisionDetection,
  type DragEndEvent,
} from '@dnd-kit/core'
import { SortableContext, useSortable, verticalListSortingStrategy } from '@dnd-kit/sortable'
import { CSS } from '@dnd-kit/utilities'
import { useState, type KeyboardEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cn } from '@/shared/lib'

export type { DragEndEvent }

const keyboardCodes = {
  start: [KeyboardCode.Space],
  cancel: [KeyboardCode.Esc],
  end: [KeyboardCode.Space, KeyboardCode.Enter],
}

export function DragArea({
  onDragEnd,
  renderOverlay,
  sortable = false,
  children,
}: {
  onDragEnd: (event: DragEndEvent) => void
  renderOverlay?: (id: string) => ReactNode
  sortable?: boolean
  children: ReactNode
}) {
  const collisionDetection: CollisionDetection | undefined = sortable ? closestCorners : undefined
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 8 } }),
    useSensor(KeyboardSensor, { keyboardCodes }),
  )
  const [active, setActive] = useState<string | null>(null)
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={collisionDetection}
      onDragStart={({ active: dragged }) => setActive(String(dragged.id))}
      onDragCancel={() => setActive(null)}
      onDragEnd={(event) => {
        setActive(null)
        onDragEnd(event)
      }}
    >
      {children}
      {renderOverlay &&
        createPortal(
          <DragOverlay dropAnimation={null} className="cursor-grabbing">
            {active === null ? null : renderOverlay(active)}
          </DragOverlay>,
          document.body,
        )}
    </DndContext>
  )
}

export function Draggable({
  id,
  children,
  className,
  onOpen,
  label,
}: {
  id: string
  children: ReactNode
  className?: string
  onOpen?: () => void
  label?: string
}) {
  const { attributes, listeners, setNodeRef, isDragging } = useDraggable({ id })
  return (
    <div
      ref={setNodeRef}
      className={cn(
        'touch-none active:cursor-grabbing',
        onOpen ? 'cursor-pointer rounded-md hover:ring-1 hover:ring-primary/40' : 'cursor-grab',
        isDragging && 'opacity-40',
        className,
      )}
      {...attributes}
      {...listeners}
      aria-label={label}
      onClick={onOpen}
      onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
        if (onOpen && event.key === 'Enter' && !isDragging) {
          event.preventDefault()
          onOpen()
          return
        }
        listeners?.onKeyDown?.(event)
      }}
    >
      {children}
    </div>
  )
}

export function SortableList({ ids, children }: { ids: string[]; children: ReactNode }) {
  return (
    <SortableContext items={ids} strategy={verticalListSortingStrategy}>
      {children}
    </SortableContext>
  )
}

export function Sortable({
  id,
  children,
  className,
  onOpen,
  label,
}: {
  id: string
  children: ReactNode
  className?: string
  onOpen?: () => void
  label?: string
}) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id })
  return (
    <div
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(
        'touch-none active:cursor-grabbing',
        onOpen ? 'cursor-pointer rounded-md hover:ring-1 hover:ring-primary/40' : 'cursor-grab',
        isDragging && 'opacity-40',
        className,
      )}
      {...attributes}
      {...listeners}
      aria-label={label}
      onClick={onOpen}
      onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
        if (onOpen && event.key === 'Enter' && !isDragging) {
          event.preventDefault()
          onOpen()
          return
        }
        listeners?.onKeyDown?.(event)
      }}
    >
      {children}
    </div>
  )
}

export function DropZone({
  id,
  children,
  className,
  label,
}: {
  id: string
  children: ReactNode
  className?: string
  label?: string
}) {
  const { setNodeRef, isOver } = useDroppable({ id })
  return (
    <div ref={setNodeRef} aria-label={label} className={cn(className, isOver && 'ring-2 ring-primary/60')}>
      {children}
    </div>
  )
}
