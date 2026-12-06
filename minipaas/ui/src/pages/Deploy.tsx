// #/deploy?host=  form for a new App or a new Version of an existing one, with the live log beside it
import { useEffect, useRef, useState, type FormEvent } from 'react'
import { envChanges, newVar, syncVars, type EnvVar, type Ev } from '../progress.ts'
import EnvEditor from '../EnvEditor.tsx'
import { Card, ContainerLogs, Log, type App } from '../ui.tsx'

export default function Deploy({ apps, initialHost, initialImage, events, pull, running, onStarted }: {
  apps: App[]; initialHost: string; initialImage: string; events: Ev[]; pull?: string; running?: number; onStarted: () => void
}) {
  const [sending, setSending] = useState(false)
  const [host, setHost] = useState(initialHost)
  const [image, setImage] = useState(initialImage)
  const [replicas, setReplicas] = useState(1)
  const [health, setHealth] = useState('/')
  const [port, setPort] = useState('')
  const [vars, setVars] = useState<EnvVar[]>([newVar()])
  const [error, setError] = useState('')
  // id of the Deployment this form started: its result decides what happens to the typed env
  const [sent, setSent] = useState<number>()
  // last Deployment started from this form (kept after it ends, so its result stays on screen)
  const [mine, setMine] = useState<number>()

  // existing App = blue-green update: start from its current settings
  const app = apps.find((a) => a.host === host.trim().toLowerCase())
  const filled = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (!app) { filled.current = undefined; return }
    if (filled.current === app.host) return
    filled.current = app.host
    setHealth(app.health_path)
    setReplicas(app.replicas.length || 1)
    setPort(app.port ? String(app.port) : '')
    setImage((i) => i || app.current?.image || '')
  }, [app])

  // env rows follow the App's var names: another host, or a deploy that added / removed some
  const keys = app?.env_keys.join(',') ?? ''
  useEffect(() => { setVars((vs) => syncVars(vs, keys ? keys.split(',') : [])) }, [keys])

  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    setError('')
    // send what the fields show: a browser autofill can change a field without telling React
    const f = new FormData(e.currentTarget)
    const field = (n: string) => String(f.get(n) ?? '').trim()
    // only changes are sent; the server keeps every other var of the running Version
    const ch = envChanges(vars)
    if ('error' in ch) return setError(ch.error)
    const env = ch.env
    setSending(true)
    const r = await fetch(`/apps/${encodeURIComponent(field('host'))}/deploy`, {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        image: field('image'),
        replicas: Number(field('replicas')) || 1,
        health_path: field('health_path') || '/',
        port: field('port') ? Number(field('port')) : undefined,
        env,
      }),
    }).catch(() => null) // minipaas down: show an error, don't leave the button stuck
    setSending(false)
    if (!r) return setError('Không kết nối được minipaas. Kiểm tra nó còn chạy rồi thử lại.')
    if (r.status === 202) {
      const { id } = await r.json()
      setSent(id)
      setMine(id)
      return onStarted()
    }
    setError(r.status === 409
      ? 'Đang có một lần triển khai khác. Chờ nó xong rồi thử lại.'
      : `${r.status}: ${await r.text()}`)
  }

  const last = events.at(-1)
  const done = last && (last.step === 'succeeded' || last.step === 'failed')
  const shown = last !== undefined && (last.id === running || last.id === mine)

  // Keep what was typed until the result is known. Succeeded: the values now live in Docker,
  // show them as existing rows. Failed: no container holds them, so keep them in the form to retry.
  useEffect(() => {
    if (sent === undefined || last?.id !== sent || !done) return
    setSent(undefined)
    if (last.step === 'succeeded') setVars(syncVars([], keys ? keys.split(',') : []))
    else setError('Triển khai thất bại (xem nhật ký). Các biến môi trường bạn nhập vẫn còn trong form: sửa rồi bấm Triển khai lại.')
  }, [sent, last?.id, last?.step, done, keys])

  return (
    <div className="grid2">
      <form className="tt-card form" onSubmit={submit}>
        <div className="card-head" style={{ marginBottom: 0 }}>
          <h2 className="tt-h3">Triển khai</h2>
          {host.trim() && (app
            ? <span className="tt-badge tt-badge--info">Cập nhật (blue-green)</span>
            : <span className="tt-badge tt-badge--outline">Ứng dụng mới</span>)}
        </div>
        <div className="tt-notice tt-small">
          Chỉ hỗ trợ ứng dụng HTTP không lưu trạng thái: mỗi replica phải trả 2xx ở health path.
          Cơ sở dữ liệu (postgres, mysql, redis…) hãy chạy riêng rồi truyền địa chỉ qua biến môi trường.
        </div>
        <div className="tt-field">
          <label className="tt-label" htmlFor="host">Host</label>
          <input className="tt-input" id="host" name="host" required placeholder="app.localhost"
            value={host} onChange={(e) => setHost(e.target.value)} />
          {app && <span className="tt-small">Đang chạy: <span className="mono">{app.current?.image ?? '—'}</span> · {app.replicas.length} replica</span>}
        </div>
        <div className="tt-field">
          <label className="tt-label" htmlFor="image">Image</label>
          <input className="tt-input mono" id="image" name="image" required placeholder="traefik/whoami:latest"
            value={image} onChange={(e) => setImage(e.target.value)} />
          {app && <span className="tt-small">Đổi tag để đổi phiên bản (vd. <span className="mono">:v2</span>). Cùng tag thì minipaas pull lại: registry có bản mới hơn thì chạy bản mới.</span>}
        </div>
        <div className="form-row3">
          <div className="tt-field">
            <label className="tt-label" htmlFor="rep">Replicas</label>
            <input className="tt-input" id="rep" name="replicas" type="number" min={1} max={10}
              value={replicas} onChange={(e) => setReplicas(Number(e.target.value))} />
          </div>
          <div className="tt-field">
            <label className="tt-label" htmlFor="hp">Health path</label>
            <input className="tt-input mono" id="hp" name="health_path" value={health}
              onChange={(e) => setHealth(e.target.value)} />
          </div>
          <div className="tt-field">
            <label className="tt-label" htmlFor="port">Port</label>
            <input className="tt-input" id="port" name="port" type="number" min={1} max={65535} placeholder="EXPOSE"
              value={port} onChange={(e) => setPort(e.target.value)} />
          </div>
        </div>
        <div className="tt-field">
          <span className="tt-label">Biến môi trường <span className="tt-small">(không bắt buộc)</span></span>
          <EnvEditor vars={vars} onChange={setVars} />
          <span className="tt-small">Giá trị chỉ nằm trong Docker: minipaas không lưu, không hiển thị lại. Biến không đổi được giữ khi triển khai lại.</span>
        </div>
        {error && running === undefined && <span className="tt-error" role="alert">{error}</span>}
        <button className="tt-btn" style={{ justifyContent: 'center' }} disabled={sending || running !== undefined}>
          {running !== undefined ? `Đang triển khai #${running}…` : sending ? 'Đang gửi…' : 'Triển khai'}
        </button>
        {running !== undefined && (
          <span className="tt-small">Mỗi lần chỉ chạy một lần triển khai. Nút sẽ bật lại khi #{running} xong.</span>
        )}
      </form>
      {/* only the Deployment running now or the one started here; older ones are in the history */}
      <Card title={shown ? `Tiến trình #${last!.id}` : 'Tiến trình'} aside={shown ? last!.host : undefined}>
        {shown ? <Log events={events} pull={pull} /> : (
          <div className="tt-empty">
            <strong>Chưa có lần triển khai nào đang chạy</strong>
            <span>Bấm Triển khai để bắt đầu; các bước hiện ở đây theo thời gian thực.</span>
            <a href="#/">Xem lịch sử triển khai</a>
          </div>
        )}
        {shown && done && (
          <div className="row" style={{ marginTop: 12 }}>
            <a className="tt-btn tt-btn--outline" href={`#/deployments/${last!.id}`}>Chi tiết #{last!.id}</a>
            {last!.step === 'succeeded' && <a className="tt-btn tt-btn--outline" href={`#/apps/${encodeURIComponent(last!.host)}`}>Xem ứng dụng</a>}
          </div>
        )}
        {shown && last!.step === 'failed' && (
          <div style={{ marginTop: 16 }}>
            <h3 className="tt-label" style={{ marginBottom: 8 }}>Nhật ký container: vì sao ứng dụng không chạy?</h3>
            <ContainerLogs key={last!.id} id={last!.id} />
          </div>
        )}
      </Card>
    </div>
  )
}
