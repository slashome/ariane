import { parseQuery } from './query'
import { checkQuery, rankOrders } from './vocabulary'
import { vocabulary } from './vocabulary.fixture'

describe('buildVocabulary', () => {
  it('gathers the statuses of every workflow once, the schema values in order and every handle', () => {
    expect(vocabulary.status.map((term) => term.value)).toEqual(['a-faire', 'fait', 'open', 'settled'])
    expect(vocabulary.people).toEqual([
      { value: 'andrea', label: 'Andrea Martel' },
      { value: 'apollo', label: 'Apollo Loxias' },
    ])
    expect(vocabulary.epic).toEqual([
      { value: 'E1', label: 'Big' },
      { value: 'a#E1', label: 'Big' },
    ])
    expect(rankOrders(vocabulary)).toEqual({ size: ['1', '2', '3', '5', '8', '13'], impact: ['low', 'medium', 'high'], priority: ['low', 'medium', 'high'] })
  })
})

describe('checkQuery', () => {
  const messages = (text: string) => checkQuery(parseQuery(text), vocabulary).map((issue) => [issue.start, issue.severity, issue.message])

  it('accepts known keys and values, whatever their case and accents', () => {
    expect(messages('status:A-FAIRE category:todo is:Closed size:<=3 size:>4 epic:e1 @Apollo free text')).toEqual([])
  })

  it('refuses a size that is not a number, and names the sizes', () => {
    expect(messages('size:M')).toEqual([[0, 'error', 'size “M” is not a number — sizes: 1, 2, 3, 5, 8, 13']])
  })

  it('reports an unknown key, an unknown value, a missing value and a forbidden comparison', () => {
    const found = messages('foo:bar status:zzz,fait is: @bob category:>todo')
    expect(found.map(([start, severity]) => [start, severity])).toEqual([
      [0, 'warning'],
      [8, 'error'],
      [24, 'warning'],
      [28, 'error'],
      [33, 'error'],
    ])
    expect(found.map(([, , message]) => message)).toEqual([
      expect.stringContaining('searched as text'),
      expect.stringContaining('no status “zzz”'),
      expect.stringContaining('needs a value'),
      expect.stringContaining('@bob'),
      expect.stringContaining('cannot compare'),
    ])
  })
})
