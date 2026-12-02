import { useCallback, useEffect, useState, type FormEvent } from 'react'
import { STEPS, mergeEvent, parseEnv, runningId, stepClasses, type Ev } from './progress.ts'

type Replica = { url: string; ready: boolean }
type App = { host: string; health_path: string; replicas: Replica[] }
type Deployment = {
  id: number; host: string; image: string; status: string
  error: string | null; started_at: string; finished_at: string | null
}
const STEP_LABEL: Record<string, string> = {
  pulling: 'Tải image', starting: 'Khởi chạy', waiting_ready: 'Chờ sẵn sàng',
  draining: 'Chuyển tải', succeeded: 'Hoàn tất', failed: 'Thất bại',
}
const STEP_BADGE: Record<string, string> = {
  succeeded: 'tt-badge--success', failed: 'tt-badge--danger',
}
// image@sha256:5ef76186c617…  (full digest stays in the tooltip)
const shortDigest = (s: string) => s.replace(/(sha256:[0-9a-f]{12})[0-9a-f]+/, '$1…')
const STATUS: Record<string, [string, string]> = {
  succeeded: ['Thành công', 'tt-badge--success'],
  failed: ['Thất bại', 'tt-badge--danger'],
  running: ['Đang chạy', 'tt-badge--info'],
}

export default function App() {
  // null = not known yet (first /apps call decides)
  const [authed, setAuthed] = useState<boolean | null>(null)
  const [apps, setApps] = useState<App[]>([])
  const [history, setHistory] = useState<Deployment[]>([])
  // progress log of ONE Deployment: the latest, or the one picked in the history table
  const [events, setEvents] = useState<Ev[]>([])

  const show = useCallback(async (id: number) => {
    const r = await fetch(`/deployments/${id}/events`)
    if (!r.ok) return
    const log: Ev[] = await r.json()
    // keep live events that arrived while this was loading
    setEvents((old) => (old[0]?.id === id && old.length > log.length ? old : log))
  }, [])

  const refresh = useCallback(async () => {
    const [a, d] = await Promise.all([fetch('/apps'), fetch('/deployments')])
    if (a.status === 401 || d.status === 401) return setAuthed(false)
    setApps(await a.json())
    setHistory(await d.json())
    setAuthed(true)
  }, [])

  useEffect(() => { refresh() }, [refresh])

  // live progress + keep Ready state fresh while logged in
  useEffect(() => {
    if (!authed) return
    // after a reload: show the latest Deployment's log, then follow live
    fetch('/deployments').then((r) => r.json()).then((rows: Deployment[]) => rows[0] && show(rows[0].id))
    const es = new EventSource('/events')
    es.onmessage = (m) => {
      const ev: Ev = JSON.parse(m.data)
      setEvents((old) => mergeEvent(old, ev))
      if (ev.step === 'succeeded' || ev.step === 'failed') refresh()
    }
    const t = setInterval(refresh, 5000)
    return () => { es.close(); clearInterval(t) }
  }, [authed, refresh, show])

  const running = runningId(history, events)

  if (authed === null) return null
  if (!authed) return <Login onDone={refresh} />

  const logout = async () => {
    await fetch('/logout', { method: 'POST' })
    setAuthed(false)
  }

  return (
    <main className="tt-main">
      <div className="top">
        <h1 className="tt-h1">minipaas<span style={{ color: 'var(--primary)' }}>.</span></h1>
        <button className="tt-btn tt-btn--outline" onClick={logout}>Đăng xuất</button>
      </div>
      <div className="stack">
        <div className="grid2">
          <DeployForm onStarted={refresh} running={running} />
          <Progress events={events} />
        </div>
        <AppsTable apps={apps} />
        <HistoryTable rows={history} selected={events[0]?.id} onSelect={show} />
      </div>
    </main>
  )
}

function Login({ onDone }: { onDone: () => void }) {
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

function DeployForm({ onStarted, running }: { onStarted: () => void; running?: number }) {
  const [sending, setSending] = useState(false)
  const [host, setHost] = useState('')
  const [image, setImage] = useState('')
  const [replicas, setReplicas] = useState(1)
  const [health, setHealth] = useState('/')
  const [envText, setEnvText] = useState('')
  const [error, setError] = useState('')

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setError('')
    const parsed = parseEnv(envText)
    if ('error' in parsed) return setError(parsed.error)
    const env = Object.keys(parsed.env).length ? parsed.env : undefined
    setSending(true)
    const r = await fetch(`/apps/${encodeURIComponent(host.trim())}/deploy`, {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ image: image.trim(), replicas, health_path: health, env }),
    }).catch(() => null) // minipaas down: show an error, don't leave the button stuck
    setSending(false)
    if (!r) return setError('Không kết nối được minipaas. Kiểm tra nó còn chạy rồi thử lại.')
    if (r.status === 202) return onStarted()
    setError(r.status === 409
      ? 'Đang có một lần triển khai khác. Chờ nó xong rồi thử lại.'
      : `${r.status}: ${await r.text()}`)
  }

  return (
    <form className="tt-card form" onSubmit={submit}>
      <h2 className="tt-h3">Triển khai</h2>
      <div className="tt-field">
        <label className="tt-label" htmlFor="host">Host</label>
        <input className="tt-input" id="host" required placeholder="app.localhost"
          value={host} onChange={(e) => setHost(e.target.value)} />
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor="image">Image</label>
        <input className="tt-input mono" id="image" required placeholder="traefik/whoami:latest"
          value={image} onChange={(e) => setImage(e.target.value)} />
      </div>
      <div className="form-row">
        <div className="tt-field">
          <label className="tt-label" htmlFor="rep">Replicas</label>
          <input className="tt-input" id="rep" type="number" min={1} max={10}
            value={replicas} onChange={(e) => setReplicas(Number(e.target.value))} />
        </div>
        <div className="tt-field">
          <label className="tt-label" htmlFor="hp">Health path</label>
          <input className="tt-input mono" id="hp" value={health}
            onChange={(e) => setHealth(e.target.value)} />
        </div>
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor="env">Biến môi trường <span className="tt-small">(không bắt buộc)</span></label>
        <textarea className="tt-input mono" id="env" rows={3} spellCheck={false} autoComplete="off"
          placeholder={'POSTGRES_PASSWORD=...\nDB_NAME=app'}
          value={envText} onChange={(e) => setEnvText(e.target.value)} />
        <span className="tt-small">Mỗi dòng một biến TÊN=giá trị. minipaas không lưu giá trị: lần triển khai sau cần gửi lại.</span>
      </div>
      {error && !running && <span className="tt-error" role="alert">{error}</span>}
      <button className="tt-btn" style={{ justifyContent: 'center' }} disabled={sending || running !== undefined}>
        {running !== undefined ? `Đang triển khai #${running}…` : sending ? 'Đang gửi…' : 'Triển khai'}
      </button>
      {running !== undefined && (
        <span className="tt-small">Mỗi lần chỉ chạy một lần triển khai. Nút sẽ bật lại khi #{running} xong.</span>
      )}
    </form>
  )
}

function Progress({ events }: { events: Ev[] }) {
  const last = events.at(-1)
  if (!last) {
    return (
      <section className="tt-card">
        <h2 className="tt-h3">Tiến trình</h2>
        <div className="tt-empty" style={{ marginTop: 16 }}>
          <strong>Chưa có lần triển khai nào đang chạy</strong>
          <span>Các bước sẽ hiện ở đây theo thời gian thực.</span>
        </div>
      </section>
    )
  }
  const cls = stepClasses(events)

  return (
    <section className="tt-card" aria-live="polite">
      <div className="card-head">
        <h2 className="tt-h3">Tiến trình #{last.id}</h2>
        <span className="tt-small">{last.host}</span>
      </div>
      <div className="steps">
        {STEPS.map((s, i) => <div key={s} className={`step ${cls[i]}`}>{STEP_LABEL[s]}</div>)}
      </div>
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
    </section>
  )
}

function AppsTable({ apps }: { apps: App[] }) {
  return (
    <section className="tt-card">
      <h2 className="tt-h3" style={{ marginBottom: 12 }}>Ứng dụng</h2>
      {apps.length === 0 ? (
        <div className="tt-empty"><strong>Chưa có ứng dụng</strong><span>Triển khai một image để bắt đầu.</span></div>
      ) : (
        <div className="tt-scroll-x">
          <table>
            <thead><tr><th>Host</th><th>Health path</th><th>Replicas</th></tr></thead>
            <tbody>
              {apps.map((a) => (
                <tr key={a.host}>
                  <td><strong>{a.host}</strong></td>
                  <td className="mono">{a.health_path}</td>
                  <td className="row">
                    {a.replicas.map((r) => (
                      <span key={r.url} className={`tt-badge ${r.ready ? 'tt-badge--success' : 'tt-badge--warning'}`}>
                        <span className="mono">{r.url.replace('http://', '')}</span>&nbsp;·&nbsp;{r.ready ? 'Ready' : 'Chưa sẵn sàng'}
                      </span>
                    ))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  )
}

function HistoryTable({ rows, selected, onSelect }: {
  rows: Deployment[]; selected?: number; onSelect: (id: number) => void
}) {
  const time = (s: string) => new Date(s).toLocaleString('vi-VN')
  // still running: time so far (the table refreshes every 5 s)
  const secs = (d: Deployment) => {
    const s = ((d.finished_at ? Date.parse(d.finished_at) : Date.now()) - Date.parse(d.started_at)) / 1000
    return `${s.toFixed(1)} s${d.finished_at ? '' : '…'}`
  }
  return (
    <section className="tt-card">
      <div className="card-head">
        <h2 className="tt-h3">Lịch sử triển khai</h2>
        <span className="tt-small">Chọn một dòng để xem nhật ký</span>
      </div>
      {rows.length === 0 ? (
        <div className="tt-empty"><strong>Chưa có lịch sử</strong></div>
      ) : (
        <div className="tt-scroll-x">
          <table>
            <thead><tr><th>#</th><th>Host</th><th>Image</th><th>Trạng thái</th><th>Bắt đầu</th><th>Thời gian</th></tr></thead>
            <tbody>
              {rows.map((d) => (
                <tr key={d.id} className={`pick ${d.id === selected ? 'picked' : ''}`}
                  onClick={() => onSelect(d.id)} title="Xem nhật ký của lần triển khai này">
                  <td className="mono">{d.id}</td>
                  <td>{d.host}</td>
                  <td className="mono">{d.image}{d.error && <div className="tt-error">{d.error}</div>}</td>
                  <td><span className={`tt-badge nowrap ${STATUS[d.status]?.[1] ?? ''}`}>{STATUS[d.status]?.[0] ?? d.status}</span></td>
                  <td className="nowrap">{time(d.started_at)}</td>
                  <td className="mono nowrap">{secs(d)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  )
}
