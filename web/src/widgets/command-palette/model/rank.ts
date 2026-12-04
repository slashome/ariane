import { foldText, highlightRanges, type Command, type Range } from '@/shared/lib'

export interface Entry {
  command: Command
  ranges: readonly Range[]
}

export interface Section {
  group: string
  entries: Entry[]
}

const matchesKeyword = 0
const titleStartsWithWholeText = 1
const everyWordStartsATitleWord = 2
const everyWordIsContainedInTitle = 3
const someWordsAreContainedInTitle = 4

function matchScore(command: Command, words: string[], whole: string): number | null {
  const title = foldText(command.title)
  const keywords = (command.keywords ?? []).map(foldText)
  if (!words.every((word) => title.includes(word) || keywords.some((keyword) => keyword.includes(word)))) {
    return null
  }
  if (keywords.includes(whole)) {
    return matchesKeyword
  }
  if (title.startsWith(whole)) {
    return titleStartsWithWholeText
  }
  const titleWords = title.split(/[\s\-_/:.,—–'’()]+/)
  if (words.every((word) => titleWords.some((titleWord) => titleWord.startsWith(word)))) {
    return everyWordStartsATitleWord
  }
  return words.every((word) => title.includes(word)) ? everyWordIsContainedInTitle : someWordsAreContainedInTitle
}

export function rankCommands(commands: Command[], text: string, limit = Infinity): Section[] {
  const whole = foldText(text.trim())
  const words = whole.split(/\s+/).filter((word) => word !== '')
  const ranked: (Entry & { score: number; index: number })[] = []
  commands.forEach((command, index) => {
    if (command.matched) {
      ranked.push({ command, ranges: [], score: 0, index })
      return
    }
    if (words.length === 0) {
      if (!command.searchOnly) {
        ranked.push({ command, ranges: [], score: 0, index })
      }
      return
    }
    const found = matchScore(command, words, whole)
    if (found !== null) {
      ranked.push({ command, ranges: highlightRanges(command.title, words), score: found, index })
    }
  })
  const sections = new Map<string, (Entry & { score: number; index: number })[]>()
  for (const entry of ranked) {
    sections.set(entry.command.group, [...(sections.get(entry.command.group) ?? []), entry])
  }
  return [...sections].map(([group, entries]) => ({
    group,
    entries: entries
      .sort((left, right) => left.score - right.score || left.index - right.index)
      .slice(0, limit)
      .map(({ command, ranges }) => ({ command, ranges })),
  }))
}
