import { makeItem } from '@/shared/api'
import { isNeverMet, storyTasks, waitsForLabel } from './story-tasks'

describe('storyTasks', () => {
  it('orders the tasks by dependency and reads which can start from the server', () => {
    const design = makeItem({ id: 'T1', parent: 'p#S1', category: 'done', status: 'done', ready: true, unmet: [] })
    const build = makeItem({ id: 'T2', parent: 'p#S1', depends_on: ['p#T3'], ready: false, unmet: [{ reference: 'p#T3', reason: 'not_done' }] })
    const prepare = makeItem({ id: 'T3', parent: 'p#S1', depends_on: ['p#T1', 'q#T9'], ready: true, unmet: [] })
    const outside = makeItem({ node: 'q', id: 'T9', category: 'done', status: 'done' })
    const rows = storyTasks([build, design, prepare], [build, design, prepare, outside])
    expect(rows.map((row) => row.task.id)).toEqual(['T1', 'T3', 'T2'])
    expect(rows.map((row) => row.ready)).toEqual([false, true, false])
    expect(rows[2]?.waitsFor.map((waitsFor) => waitsFor.item?.id)).toEqual(['T3'])
  })

  it('keeps a task waiting on dropped work, even with every other dependency done', () => {
    const dropped = makeItem({ id: 'T1', category: 'dropped', status: 'dropped' })
    const task = makeItem({ id: 'T2', parent: 'p#S1', depends_on: ['p#T1'], ready: false, unmet: [{ reference: 'p#T1', reason: 'dropped' }] })
    const [row] = storyTasks([task], [dropped, task])
    expect(row?.ready).toBe(false)
    expect(row?.waitsFor).toEqual([{ reference: 'p#T1', reason: 'dropped', item: dropped }])
    expect(row?.waitsFor.every(isNeverMet)).toBe(true)
  })

  it('names what holds a task back even when it is no item of the list', () => {
    const task = makeItem({
      id: 'T2',
      ready: false,
      unmet: [
        { reference: 'p#T404', reason: 'missing' },
        { reference: 'p@1.0', reason: 'release_not_delivered' },
      ],
    })
    const [row] = storyTasks([task], [task])
    expect(row?.waitsFor.map((waitsFor) => [waitsFor.reference, waitsFor.item, isNeverMet(waitsFor)])).toEqual([
      ['p#T404', null, true],
      ['p@1.0', null, false],
    ])
    expect(waitsForLabel('release_not_delivered')).toBe('Release not delivered yet')
  })

  it('does not start a task the server has not judged, nor a blocked or finished one', () => {
    const unknown = makeItem({ id: 'T1' })
    const blocked = makeItem({ id: 'T2', category: 'blocked', status: 'blocked', ready: true, unmet: [] })
    const done = makeItem({ id: 'T3', category: 'done', status: 'done', ready: true, unmet: [] })
    expect(storyTasks([unknown, blocked, done], []).map((row) => row.ready)).toEqual([false, false, false])
  })
})
