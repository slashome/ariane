import { useParams } from 'react-router'
import { referenceFromSplat } from '@/shared/config'
import { ItemView } from '@/widgets/item-view'

export function ItemPage({ sectionLabel }: { sectionLabel: string }) {
  const { '*': splat } = useParams()
  return (
    <div className="p-6">
      <ItemView reference={referenceFromSplat(splat)} sectionLabel={sectionLabel} />
    </div>
  )
}
