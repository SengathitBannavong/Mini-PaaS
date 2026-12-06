// Types and pieces shared by the pages
import { useState, type FormEvent, type ReactNode } from 'react'
import { STEPS, duration, shortDigest, stepClasses, time, type Ev } from './progress.ts'

export type Replica = { url: string; ready: boolean }
export type Deployment = {
  id: number; host: string; image: string; digest: string | null; status: string
  error: string | null; started_at: string; finished_at: string | null
}
export type App = {
  host: string; health_path: string; replicas: Replica[]; port: number | null
  env_keys: string[]; current: Deployment | null; last: Deployment | null
}

export const STEP_LABEL: Record<string, string> = {
  pulling: 'Tải image', starting: 'Khởi chạy', waiting_ready: 'Chờ sẵn sàng',
  draining: 'Chuyển tải', succeeded: 'Hoàn tất', failed: 'Thất bại', removed: 'Đã xoá ứng dụng',
}
const STEP_BADGE: Record<string, string> = { succeeded: 'tt-badge--success', failed: 'tt-badge--danger' }
const STATUS: Record<string, [string, string]> = {
  succeeded: ['Thành công', 'tt-badge--success'],
  failed: ['Thất bại', 'tt-badge--danger'],
  running: ['Đang chạy', 'tt-badge--info'],
  removed: ['Đã xoá', 'tt-badge--gone'],
}

export function Status({ status }: { status: string }) {
  return <span className={`tt-badge nowrap ${STATUS[status]?.[1] ?? ''}`}>{STATUS[status]?.[0] ?? status}</span>
}

export function Card({ title, aside, children }: { title: ReactNode; aside?: ReactNode; children: ReactNode }) {
  return (
    <section className="tt-card">
      <div className="card-head"><h2 className="tt-h3">{title}</h2>{aside && <span className="tt-small">{aside}</span>}</div>
      {children}
    </section>
  )
}

export function Login({ onDone }: { onDone: () => void }) {
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    const r = await fetch('/login', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    })
    if (r.ok) return onDone()
    setError(r.status === 404
      ? 'Đăng nhập trình duyệt chưa bật. Đặt MINIPAAS_ADMIN_HASH rồi khởi động lại minipaas.'
      : 'Sai mật khẩu. Kiểm tra lại rồi thử lần nữa.')
  }

  return (
    <form className="tt-card login form" onSubmit={submit}>
      <h1 className="tt-h2">minipaas<span style={{ color: 'var(--primary)' }}>.</span></h1>
      <div className="tt-field">
        <label className="tt-label" htmlFor="pw">Mật khẩu quản trị</label>
        <input className="tt-input" id="pw" type="password" autoFocus value={password}
          onChange={(e) => setPassword(e.target.value)}
          aria-invalid={!!error} aria-describedby="pw-err" />
        {error && <span className="tt-error" id="pw-err">{error}</span>}
      </div>
      <button className="tt-btn" style={{ justifyContent: 'center' }}>Đăng nhập</button>
    </form>
  )
}

/** Step bar + log table of one Deployment. `pull` = live "x/y layers · MB" while pulling. */
export function Log({ events, pull }: { events: Ev[]; pull?: string }) {
  const last = events.at(-1)
  if (!last) return <div className="tt-empty"><strong>Chưa có nhật ký</strong><span>Các bước sẽ hiện ở đây theo thời gian thực.</span></div>
  const cls = stepClasses(events)
  return (
    <div aria-live="polite">
      {/* a deleted App's history row has no deploy steps */}
      {last.step !== 'removed' && <div className="steps">
        {STEPS.map((s, i) => <div key={s} className={`step ${cls[i]}`}>{STEP_LABEL[s]}</div>)}
      </div>}
      {pull && last.step === 'pulling' && <div className="tt-small mono pull">Đang tải: {pull}</div>}
      <table className="log">
        <thead><tr><th>Giờ</th><th>Bước</th><th>Chi tiết</th></tr></thead>
        <tbody>
          {events.map((e, i) => (
            <tr key={i}>
              <td className="mono nowrap">
                {new Date(e.at).toLocaleTimeString('vi-VN')}
                <div className="tt-small">+{((Date.parse(e.at) - Date.parse(events[0].at)) / 1000).toFixed(1)} s</div>
              </td>
              <td><span className={`tt-badge nowrap ${STEP_BADGE[e.step] ?? 'tt-badge--outline'}`}>
                {STEP_LABEL[e.step] ?? e.step}</span></td>
              <td className={e.step === 'failed' ? 'tt-error' : 'detail'} title={e.detail}>
                {shortDigest(e.detail) || '—'}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

/** Deployments, newest first; a row opens its detail page. `withHost` = show the App column. */
export function History({ rows, withHost }: { rows: Deployment[]; withHost?: boolean }) {
  if (rows.length === 0) return <div className="tt-empty"><strong>Chưa có lịch sử</strong></div>
  return (
    <div className="tt-scroll-x">
      <table>
        <thead><tr><th>#</th>{withHost && <th>Host</th>}<th>Image</th><th>Trạng thái</th><th>Bắt đầu</th><th>Thời gian</th></tr></thead>
        <tbody>
          {rows.map((d) => (
            <tr key={d.id} className="pick" onClick={() => { location.hash = `#/deployments/${d.id}` }}
              title="Xem chi tiết lần triển khai này">
              <td className="mono"><a href={`#/deployments/${d.id}`}>{d.id}</a></td>
              {withHost && <td>{d.host}</td>}
              <td className="mono">{d.image}{d.error && <div className="tt-error">{d.error}</div>}</td>
              <td><Status status={d.status} /></td>
              <td className="nowrap">{time(d.started_at)}</td>
              <td className="mono nowrap">{duration(d)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

export function Replicas({ replicas }: { replicas: Replica[] }) {
  return (
    <div className="row">
      {replicas.map((r) => (
        <span key={r.url} className={`tt-badge ${r.ready ? 'tt-badge--success' : 'tt-badge--warning'}`}>
          <span className="mono">{r.url.replace('http://', '')}</span>&nbsp;·&nbsp;{r.ready ? 'Ready' : 'Chưa sẵn sàng'}
        </span>
      ))}
    </div>
  )
}

type ContainerLog = { container: string; status: string; lines: string[] }

/** Container log of a Deployment's Replicas, fetched from Docker when asked (never stored). */
export function ContainerLogs({ id }: { id: number }) {
  const [logs, setLogs] = useState<ContainerLog[]>()
  const [note, setNote] = useState('')
  const [busy, setBusy] = useState(false)

  const load = async (from: 'end' | 'start') => {
    setBusy(true); setNote('')
    const r = await fetch(`/deployments/${id}/logs?lines=50&from=${from}`).catch(() => null)
    setBusy(false)
    if (!r) return setNote('Không kết nối được minipaas.')
    if (r.ok) return setLogs(await r.json())
    setLogs(undefined)
    setNote(r.status === 404
      ? 'Container của lần triển khai này không còn (đã được thay bằng phiên bản mới hoặc đã xoá).'
      : `${r.status}: ${await r.text()}`)
  }

  return (
    <div className="stack" style={{ gap: 12 }}>
      <div className="row" style={{ alignItems: 'center' }}>
        <button type="button" className="tt-btn tt-btn--outline btn-sm" disabled={busy} onClick={() => load('end')}>50 dòng cuối</button>
        <button type="button" className="tt-btn tt-btn--outline btn-sm" disabled={busy} onClick={() => load('start')}>50 dòng đầu</button>
        {(logs || note) && <button type="button" className="tt-btn tt-btn--outline btn-sm" onClick={() => { setLogs(undefined); setNote('') }}>Ẩn log</button>}
        <span className="tt-small">Đọc trực tiếp từ Docker, minipaas không lưu. Log của ứng dụng có thể chứa dữ liệu nhạy cảm.</span>
      </div>
      {note && <span className="tt-small">{note}</span>}
      {logs?.map((c) => (
        <div key={c.container}>
          <div className="tt-small"><span className="mono">{c.container}</span> · {c.status}</div>
          <pre className="clog">{c.lines.length ? c.lines.join('\n') : '(log trống)'}</pre>
        </div>
      ))}
    </div>
  )
}
