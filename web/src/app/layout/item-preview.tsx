import { useItems } from '@/entities/item'
import { searchParamKeys } from '@/shared/config'
import { useSearchParam } from '@/shared/lib'
import { ItemDetails } from '@/widgets/item-details'

export function ItemPreview() {
  const { data: items = [] } = useItems()
  const [path, setPath] = useSearchParam(searchParamKeys.preview)
  const item = path === null ? null : (items.find((entry) => entry.path === path) ?? null)
  return <ItemDetails item={item} onClose={() => setPath(null)} />
}
