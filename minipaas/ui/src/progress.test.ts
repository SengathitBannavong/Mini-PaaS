// node --test (npm test): no test framework needed
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mergeEvent, parseEnv, runningId, stepClasses, type Ev } from './progress.ts'

const ev = (id: number, step: string, at: string): Ev => ({ id, host: 'a.localhost', step, detail: '', at })

test('mergeEvent: appends, skips the same event twice, a new Deployment replaces the log', () => {
  const a = ev(1, 'pulling', 't1')
  const b = ev(1, 'starting', 't2')
  assert.deepEqual(mergeEvent([a], b), [a, b])
  // bug: after a reload the recorded log and the live stream both had `b`
  assert.deepEqual(mergeEvent([a, b], b), [a, b])
  // bug: the first event of a new Deployment was wiped when the form cleared the log after 202
  assert.deepEqual(mergeEvent([a, b], ev(2, 'pulling', 't3')), [ev(2, 'pulling', 't3')])
})

test('stepClasses: running, succeeded, failed at the step reached', () => {
  const run = [ev(1, 'pulling', 't1'), ev(1, 'starting', 't2'), ev(1, 'waiting_ready', 't3')]
  assert.deepEqual(stepClasses(run), ['step--done', 'step--done', 'step--now', '', ''])

  const ok = [...run, ev(1, 'draining', 't4'), ev(1, 'succeeded', 't5')]
  assert.deepEqual(stepClasses(ok), Array(5).fill('step--done'))

  const pullFailed = [ev(1, 'pulling', 't1'), ev(1, 'failed', 't2')]
  assert.deepEqual(stepClasses(pullFailed), ['step--failed', '', '', '', ''])

  assert.deepEqual(stepClasses([]), ['', '', '', '', ''])
})

test('runningId: from history, or from a live log that has not ended', () => {
  const done = [ev(1, 'pulling', 't1'), ev(1, 'succeeded', 't2')]
  assert.equal(runningId([{ id: 1, status: 'succeeded' }], done), undefined)
  assert.equal(runningId([{ id: 2, status: 'running' }, { id: 1, status: 'failed' }], []), 2)
  // just after 202: the live log is ahead of the history refresh
  assert.equal(runningId([{ id: 1, status: 'succeeded' }], [ev(2, 'pulling', 't3')]), 2)
})

test('parseEnv: KEY=VALUE lines, value keeps = and spaces, bad lines name their number', () => {
  assert.deepEqual(parseEnv(''), { env: {} })
  assert.deepEqual(
    parseEnv('POSTGRES_PASSWORD=a=b c\r\n\n# comment\n DB_NAME =app\nEMPTY='),
    { env: { POSTGRES_PASSWORD: 'a=b c', DB_NAME: 'app', EMPTY: '' } },
  )
  for (const bad of ['NOEQUALS', '=v', '1X=v', 'A-B=v']) {
    assert.ok('error' in parseEnv(`OK=1\n${bad}`), bad)
    assert.match((parseEnv(`OK=1\n${bad}`) as { error: string }).error, /dòng 2/)
  }
})
