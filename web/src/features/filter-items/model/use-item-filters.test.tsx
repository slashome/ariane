import { act, renderHook } from '@testing-library/react'
import type { ReactNode } from 'react'
import { MemoryRouter, useLocation } from 'react-router'
import { setIncludeDescendants } from './descendants'
import { useItemFilters } from './use-item-filters'

function at(url: string) {
  return ({ children }: { children: ReactNode }) => <MemoryRouter initialEntries={[url]}>{children}</MemoryRouter>
}

function useFiltersAndSearch() {
  return { ...useItemFilters(), search: useLocation().search }
}

afterEach(() => {
  act(() => setIncludeDescendants(false))
})

describe('useItemFilters', () => {
  it('includes the sub-nodes when the address asks for them, whatever the stored toggle', () => {
    act(() => setIncludeDescendants(false))
    const { result } = renderHook(useFiltersAndSearch, { wrapper: at('/questions?node=p&descendants=1') })
    expect(result.current.filters.includeDescendants).toBe(true)
  })

  it('leaves the sub-nodes out when the address says so, whatever the stored toggle', () => {
    act(() => setIncludeDescendants(true))
    const { result } = renderHook(useFiltersAndSearch, { wrapper: at('/questions?node=p&descendants=0') })
    expect(result.current.filters.includeDescendants).toBe(false)
  })

  it('follows the stored toggle without the parameter', () => {
    act(() => setIncludeDescendants(true))
    const { result } = renderHook(useFiltersAndSearch, { wrapper: at('/questions?node=p') })
    expect(result.current.filters.includeDescendants).toBe(true)
  })

  it('hands control back to the stored toggle once the switch is used', () => {
    act(() => setIncludeDescendants(true))
    const { result } = renderHook(useFiltersAndSearch, { wrapper: at('/questions?node=p&descendants=1') })
    act(() => result.current.setIncludeDescendants(false))
    expect(result.current.filters.includeDescendants).toBe(false)
    expect(result.current.search).toBe('?node=p')
  })
})
