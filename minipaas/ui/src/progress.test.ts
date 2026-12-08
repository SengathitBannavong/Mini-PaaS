// node --test (npm test): no test framework needed
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { appLink, envChanges, pasteVars, syncVars, mergeEvent, parseEnv, parseRoute, runningId, stepClasses, stepTimes, type Ev } from './progress.ts'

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
  // after a reload the latest row can be an App deletion: its log ends with 'removed'
  assert.equal(runningId([{ id: 3, status: 'removed' }], [ev(3, 'removed', 't4')]), undefined)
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

test('parseRoute: the 4 pages, unknown hash -> apps', () => {
  assert.deepEqual(parseRoute(''), { page: 'apps' })
  assert.deepEqual(parseRoute('#/'), { page: 'apps' })
  assert.deepEqual(parseRoute('#/deploy'), { page: 'deploy', host: '', image: '' })
  assert.deepEqual(parseRoute('#/deploy?host=a.localhost&image=x%40sha256%3A1'), { page: 'deploy', host: 'a.localhost', image: 'x@sha256:1' })
  assert.deepEqual(parseRoute('#/apps/a.localhost'), { page: 'app', host: 'a.localhost' })
  assert.deepEqual(parseRoute('#/deployments/12'), { page: 'deployment', id: 12 })
  assert.deepEqual(parseRoute('#/deployments/x'), { page: 'apps' })
  assert.deepEqual(parseRoute('#/nope'), { page: 'apps' })
})

test('appLink only for hosts that resolve to this machine; stepTimes measures to the next event', () => {
  assert.equal(appLink('a.localhost'), 'http://a.localhost:3000/')
  assert.equal(appLink('example.com'), undefined)
  const at = (s: number) => new Date(Date.UTC(2026, 0, 1, 0, 0, s)).toISOString()
  const ev = (step: string, s: number): Ev => ({ id: 1, host: 'h', step, detail: '', at: at(s) })
  assert.deepEqual(stepTimes([ev('pulling', 0), ev('starting', 2), ev('succeeded', 5)]),
    [{ step: 'pulling', ms: 2000 }, { step: 'starting', ms: 3000 }, { step: 'succeeded', ms: undefined }])
})

test('envChanges: kept rows send nothing, edits set, removals send null, bad or doubled names fail', () => {
  const v = (name: string, value: string, existing: boolean, mode: 'keep' | 'edit' | 'remove') => ({ name, value, existing, mode })
  assert.deepEqual(envChanges([v('A', '', true, 'keep'), v('', '', false, 'edit')]), {})
  assert.deepEqual(
    envChanges([v('A', '', true, 'keep'), v('B', 'x=y', true, 'edit'), v('C', '', true, 'remove'), v(' NEW ', '', false, 'edit')]),
    { env: { B: 'x=y', C: null, NEW: '' } },
  )
  assert.ok('error' in envChanges([v('1X', 'v', false, 'edit')]))
  assert.ok('error' in envChanges([v('A', '1', false, 'edit'), v('A', '2', false, 'edit')]))
})

test('syncVars: rows follow the App env names, typed rows survive, a deployed name becomes existing', () => {
  const keep = (name: string) => ({ name, value: '', existing: true, mode: 'keep' as const })
  const typed = (name: string, value: string) => ({ name, value, existing: false, mode: 'edit' as const })
  const blank = typed('', '')
  assert.deepEqual(syncVars([blank], ['A']), [keep('A'), blank])
  const removing = { ...keep('A'), mode: 'remove' as const }
  assert.deepEqual(syncVars([removing, typed('N', '1')], ['A', 'B']), [removing, keep('B'), typed('N', '1')])
  // after a deploy that added N, N is an existing var; another App (no keys) drops A
  assert.deepEqual(syncVars([keep('A'), typed('N', '1')], ['A', 'N']), [keep('A'), keep('N'), blank])
  assert.deepEqual(syncVars([keep('A')], []), [blank])
})

test('pasteVars: a .env replaces the row it was pasted into, updates names already there', () => {
  const keep = { name: 'A', value: '', existing: true, mode: 'keep' as const }
  const blank = { name: '', value: '', existing: false, mode: 'edit' as const }
  assert.deepEqual(pasteVars([keep, blank], 1, 'A=1\nB=2'), [
    { ...keep, value: '1', mode: 'edit' },
    { name: 'B', value: '2', existing: false, mode: 'edit' },
  ])
  assert.equal(pasteVars([blank], 0, 'plain text'), null)
})
