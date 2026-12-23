import { FileText, Folder, TriangleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import { Link } from 'react-router'
import type { Pointer } from '@/shared/api'
import { filesSearch, routes } from '@/shared/config'
import { cn } from '@/shared/lib'
import { describeResolution, isTrouble, pointerPlace } from '../model/pointers'

export function PointerLink({ node, pointer, children }: { node: string; pointer: Pointer; children: ReactNode }) {
  const trouble = isTrouble(pointer.resolution)
  const directory = pointer.resolution.state === 'found' && pointer.resolution.kind === 'directory'
  const Icon = trouble ? TriangleAlert : directory ? Folder : FileText
  return (
    <Link
      to={{ pathname: routes.files, search: filesSearch(pointerPlace(node, pointer)) }}
      title={`${pointer.path} — ${describeResolution(pointer.resolution)}`}
      data-pointer={pointer.resolution.state}
      className={cn('text-primary', trouble && 'text-amber-700 decoration-dotted dark:text-amber-300')}
    >
      <Icon className="mr-0.5 inline size-3.5 align-[-0.15em]" aria-hidden />
      {children}
    </Link>
  )
}
