import { useSyncExternalStore } from 'react'

const storageKey = 'ariane.scope.descendants'
const listeners = new Set<() => void>()
let current = read()

function read(): boolean {
  try {
    return localStorage.getItem(storageKey) === '1'
  } catch {
    return false
  }
}

export function includeDescendantsFrom(param: string | null, stored: boolean): boolean {
  if (param === '1') {
    return true
  }
  if (param === '0') {
    return false
  }
  return stored
}

export function setIncludeDescendants(include: boolean) {
  current = include
  try {
    localStorage.setItem(storageKey, include ? '1' : '0')
  } catch {}
  listeners.forEach((listener) => listener())
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function useIncludeDescendants(): boolean {
  return useSyncExternalStore(subscribe, () => current, () => false)
}
