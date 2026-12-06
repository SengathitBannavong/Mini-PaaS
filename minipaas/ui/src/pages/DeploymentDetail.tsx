// #/deployments/:id  one Deployment: what, result, time per step, full log (live if it is running)
import { useEffect, useState } from 'react'
import { STEP_LABEL, duration, isDone, stepTimes, time, type Ev } from '../progress.ts'
import { Card, ContainerLogs, Log, Status, type Deployment } from '../ui.tsx'

export default function DeploymentDetail({ id, live, pull }: { id: number; live: Ev[]; pull?: string }) {
  const isLive = live[0]?.id === id
  const [d, own] = useRecorded(id, isLive && isDone(live.at(-1)))

  // running now: the live log is newer than the recorded one
  const log = isLive && live.length >= own.length ? live : own
  if (d === undefined) return null
  if (d === null) return <Card title={`#${id}`}><div className="tt-empty"><strong>Không có lần triển khai này</strong></div></Card>

  return (
    <div className="stack">
      <Summary d={d} log={log} />
      <Card title="Nhật ký"><Log events={log} pull={isLive ? pull : undefined} /></Card>
      {d.status !== 'removed' && <Card title="Nhật ký container" aside="stdout + stderr của các replica"><ContainerLogs key={id} id={id} /></Card>}
    </div>
  )
}

/** The recorded row and log; fetched again when the live Deployment ends. d: undefined = loading, null = none */
function useRecorded(id: number, ended: boolean): [Deployment | null | undefined, Ev[]] {
  const [d, setD] = useState<Deployment | null | undefined>(undefined)
  const [own, setOwn] = useState<Ev[]>([])
  useEffect(() => {
    fetch(`/deployments/${id}`).then((r) => (r.ok ? r.json() : null)).then(setD)
    fetch(`/deployments/${id}/events`).then((r) => (r.ok ? r.json() : [])).then(setOwn)
  }, [id, ended])
  return [d, own]
}

function Summary({ d, log }: { d: Deployment; log: Ev[] }) {
  return (
    <Card title={<>{d.status === 'removed' ? 'Xoá ứng dụng' : 'Lần triển khai'} #{d.id} <Status status={d.status} /></>} aside={<a href={`#/apps/${encodeURIComponent(d.host)}`}>← {d.host}</a>}>
      <dl className="facts">
        <dt>Image</dt><dd className="mono">{d.image}</dd>
        <dt>Digest</dt><dd className="detail">{d.digest ?? '—'}</dd>
        <dt>Bắt đầu</dt><dd>{time(d.started_at)}</dd>
        <dt>Thời gian</dt><dd className="mono">{duration(d)}</dd>
        {d.error && <><dt>Lỗi</dt><dd className="tt-error mono">{d.error}</dd></>}
        <dt>Từng bước</dt>
        <dd className="row">{stepTimes(log).filter((s) => s.ms !== undefined).map((s) => (
          <span key={s.step} className="tt-badge tt-badge--outline nowrap">{STEP_LABEL[s.step] ?? s.step} · {(s.ms! / 1000).toFixed(1)} s</span>
        ))}</dd>
      </dl>
      {d.status === 'succeeded' && d.digest && (
        <div className="row" style={{ marginTop: 16 }}>
          <a className="tt-btn tt-btn--outline" title="Chạy lại đúng digest này (quay về phiên bản này)"
            href={`#/deploy?host=${encodeURIComponent(d.host)}&image=${encodeURIComponent(d.digest)}`}>Triển khai lại phiên bản này</a>
        </div>
      )}
    </Card>
  )
}
