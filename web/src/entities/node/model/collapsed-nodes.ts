import { useSyncExternalStore } from 'react'

const storageKey = 'ariane.node-picker.collapsed'
const listeners = new Set<() => void>()
let memory = '[]'
let unsaved: { over: string; raw: string } | null = null
let cache: { raw: string; paths: ReadonlySet<string> } = { raw: '[]', paths: new Set() }

function stored(): string | null {
  try {
    return localStorage.getItem(storageKey) ?? '[]'
  } catch {
    return null
  }
}

function readRaw(): string {
  const raw = stored()
  if (raw === null) {
    return memory
  }
  if (unsaved !== null && unsaved.over === raw) {
    return unsaved.raw
  }
  unsaved = null
  return raw
}

function parse(raw: string): ReadonlySet<string> {
  try {
    const stored: unknown = JSON.parse(raw)
    return new Set(Array.isArray(stored) ? stored.filter((entry): entry is string => typeof entry === 'string') : [])
  } catch {
    return new Set()
  }
}

function snapshot(): ReadonlySet<string> {
  const raw = readRaw()
  if (raw !== cache.raw) {
    cache = { raw, paths: parse(raw) }
  }
  return cache.paths
}

function write(paths: ReadonlySet<string>) {
  const raw = JSON.stringify([...paths].sort())
  const over = stored()
  memory = raw
  try {
    localStorage.setItem(storageKey, raw)
    unsaved = null
  } catch {
    unsaved = over === null ? null : { over, raw }
  }
  listeners.forEach((listener) => listener())
}

export function toggleCollapsedNode(path: string) {
  const next = new Set(snapshot())
  if (next.has(path)) {
    next.delete(path)
  } else {
    next.add(path)
  }
  write(next)
}

export function expandNodes(paths: string[]) {
  const current = snapshot()
  if (paths.some((path) => current.has(path))) {
    write(new Set([...current].filter((path) => !paths.includes(path))))
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function useCollapsedNodes(): ReadonlySet<string> {
  return useSyncExternalStore(subscribe, snapshot, snapshot)
}
