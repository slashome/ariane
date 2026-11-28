export function isApple(platform: string): boolean {
  return /mac|iphone|ipad|ipod/i.test(platform)
}

export function isPaletteShortcut(
  event: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>,
  apple: boolean,
): boolean {
  const command = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey
  return command && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'k'
}

export function currentPlatform(): string {
  const agent = navigator as Navigator & { userAgentData?: { platform?: string } }
  return agent.userAgentData?.platform ?? navigator.platform
}
