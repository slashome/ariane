import { type ChangeScope, queryKeys } from '@/shared/api'

const schema: unknown = queryKeys.schema[0]
const proxy: unknown = queryKeys.proxy[0]

export function refetchedOn(scope: ChangeScope, queryKey: readonly unknown[]): boolean {
  const [root] = queryKey
  switch (scope) {
    case 'proxy':
      return root === proxy
    case 'tree':
      return root !== schema && root !== proxy
    case 'all':
      return root !== schema
  }
}
