// #/deploy?host=  form for a new App or a new Version of an existing one, with the live log beside it
import { useEffect, useRef, useState, type FormEvent } from 'react'
import { envChanges, isDone, newVar, syncVars, type EnvVar, type Ev } from '../progress.ts'
import EnvEditor from '../EnvEditor.tsx'
import { Card, ContainerLogs, Log, type App } from '../ui.tsx'

type Fields = { host: string; image: string; replicas: number; health_path: string; port: string }
type SetFields = (patch: Partial<Fields>) => void

export default function Deploy({ apps, initialHost, initialImage, events, pull, running, onStarted }: {
  apps: App[]; initialHost: string; initialImage: string; events: Ev[]; pull?: string; running?: number; onStarted: () => void
}) {
  const [fields, setFields] = useState<Fields>({ host: initialHost, image: initialImage, replicas: 1, health_path: '/', port: '' })
  const set: SetFields = (patch) => setFields((f) => ({ ...f, ...patch }))
  const [vars, setVars] = useState<EnvVar[]>([newVar()])
  const app = apps.find((a) => a.host === fields.host.trim().toLowerCase())
  useFillFromApp(app, setFields)
  const keys = app?.env_keys.join(',') ?? ''
  useEnvRows(keys, setVars)

  const last = events.at(-1)
  const { submit, sending, error, mine } = useSubmit({ vars, setVars, keys, last, onStarted })
  const shown = last !== undefined && (last.id === running || last.id === mine)

  return (
    <div className="grid2">
      <form className="tt-card form" onSubmit={submit}>
        <AppFields fields={fields} set={set} app={app} />
        <div className="tt-field">
          <span className="tt-label">Biến môi trường <span className="tt-small">(không bắt buộc)</span></span>
          <EnvEditor vars={vars} onChange={setVars} />
          <span className="tt-small">Giá trị chỉ nằm trong Docker: minipaas không lưu, không hiển thị lại. Biến không đổi được giữ khi triển khai lại.</span>
        </div>
        {error && running === undefined && <span className="tt-error" role="alert">{error}</span>}
        <SubmitButton sending={sending} running={running} />
      </form>
      <Progress last={shown ? last : undefined} events={events} pull={pull} />
    </div>
  )
}

/**
 * Submit the form and handle the result of the Deployment it started.
 * `mine` = that Deployment's id, kept after it ends so its result stays on screen.
 */
function useSubmit({ vars, setVars, keys, last, onStarted }: {
  vars: EnvVar[]; setVars: (v: EnvVar[]) => void; keys: string; last?: Ev; onStarted: () => void
}) {
  const [sending, setSending] = useState(false)
  const [error, setError] = useState('')
  // id of the Deployment this form started, until its result decides what happens to the typed env
  const [sent, setSent] = useState<number>()
  const [mine, setMine] = useState<number>()
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    setError('')
    // only changes are sent; the server keeps every other var of the running Version
    const ch = envChanges(vars)
    if ('error' in ch) return setError(ch.error)
    setSending(true)
    const r = await postDeploy(new FormData(e.currentTarget), ch.env)
    setSending(false)
    if (r?.status !== 202) return setError(await deployError(r))
    const { id } = await r.json()
    setSent(id)
    setMine(id)
    onStarted()
  }

  // Keep what was typed until the result is known. Succeeded: the values now live in Docker,
  // show them as existing rows. Failed: no container holds them, so keep them in the form to retry.
  const done = isDone(last)
  useEffect(() => {
    if (sent === undefined || last?.id !== sent || !done) return
    /* oxlint-disable react/set-state-in-effect -- reacts to the SSE log, an external system */
    setSent(undefined)
    if (last.step === 'succeeded') setVars(syncVars([], keys ? keys.split(',') : []))
    else setError('Triển khai thất bại (xem nhật ký). Các biến môi trường bạn nhập vẫn còn trong form: sửa rồi bấm Triển khai lại.')
    /* oxlint-enable react/set-state-in-effect */
  }, [sent, last?.id, last?.step, done, keys, setVars])
  return { submit, sending, error, mine }
}

/** Existing App = blue-green update: start from its current settings, once per host */
function useFillFromApp(app: App | undefined, setFields: (f: (old: Fields) => Fields) => void) {
  const filled = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (!app) { filled.current = undefined; return }
    if (filled.current === app.host) return
    filled.current = app.host
    // oxlint-disable-next-line react/set-state-in-effect -- the App list arrives after the form opens
    setFields((f) => ({
      ...f,
      health_path: app.health_path,
      replicas: app.replicas.length || 1,
      port: app.port ? String(app.port) : '',
      image: f.image || app.current?.image || '',
    }))
  }, [app, setFields])
}

/** Env rows follow the App's var names: another host, or a deploy that added / removed some */
function useEnvRows(keys: string, setVars: (f: (old: EnvVar[]) => EnvVar[]) => void) {
  useEffect(() => {
    // oxlint-disable-next-line react/set-state-in-effect -- names come from the App list, refreshed every 5 s
    setVars((vs) => syncVars(vs, keys ? keys.split(',') : []))
  }, [keys, setVars])
}

/** Send what the fields show: a browser autofill can change a field without telling React. null = minipaas down */
function postDeploy(form: FormData, env: Record<string, string | null> | undefined): Promise<Response | null> {
  const field = (n: string) => String(form.get(n) ?? '').trim()
  return fetch(`/apps/${encodeURIComponent(field('host'))}/deploy`, {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      image: field('image'),
      replicas: Number(field('replicas')) || 1,
      health_path: field('health_path') || '/',
      port: field('port') ? Number(field('port')) : undefined,
      env,
    }),
  }).catch(() => null)
}

async function deployError(r: Response | null): Promise<string> {
  if (!r) return 'Không kết nối được minipaas. Kiểm tra nó còn chạy rồi thử lại.'
  if (r.status === 409) return 'Đang có một lần triển khai khác. Chờ nó xong rồi thử lại.'
  return `${r.status}: ${await r.text()}`
}

function AppFields({ fields, set, app }: { fields: Fields; set: SetFields; app?: App }) {
  return (
    <>
      <div className="card-head" style={{ marginBottom: 0 }}>
        <h2 className="tt-h3">Triển khai</h2>
        {fields.host.trim() && (app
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
          value={fields.host} onChange={(e) => set({ host: e.target.value })} />
        {app && <span className="tt-small">Đang chạy: <span className="mono">{app.current?.image ?? '—'}</span> · {app.replicas.length} replica</span>}
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor="image">Image</label>
        <input className="tt-input mono" id="image" name="image" required placeholder="traefik/whoami:latest"
          value={fields.image} onChange={(e) => set({ image: e.target.value })} />
        {app && <span className="tt-small">Đổi tag để đổi phiên bản (vd. <span className="mono">:v2</span>). Cùng tag thì minipaas pull lại: registry có bản mới hơn thì chạy bản mới.</span>}
      </div>
      <ReplicaFields fields={fields} set={set} />
    </>
  )
}

function ReplicaFields({ fields, set }: { fields: Fields; set: SetFields }) {
  return (
    <div className="form-row3">
      <div className="tt-field">
        <label className="tt-label" htmlFor="rep">Replicas</label>
        <input className="tt-input" id="rep" name="replicas" type="number" min={1} max={10}
          value={fields.replicas} onChange={(e) => set({ replicas: Number(e.target.value) })} />
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor="hp">Health path</label>
        <input className="tt-input mono" id="hp" name="health_path" value={fields.health_path}
          onChange={(e) => set({ health_path: e.target.value })} />
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor="port">Port</label>
        <input className="tt-input" id="port" name="port" type="number" min={1} max={65535} placeholder="EXPOSE"
          value={fields.port} onChange={(e) => set({ port: e.target.value })} />
      </div>
    </div>
  )
}

function SubmitButton({ sending, running }: { sending: boolean; running?: number }) {
  if (running !== undefined) {
    return (
      <>
        <button className="tt-btn" style={{ justifyContent: 'center' }} disabled>Đang triển khai #{running}…</button>
        <span className="tt-small">Mỗi lần chỉ chạy một lần triển khai. Nút sẽ bật lại khi #{running} xong.</span>
      </>
    )
  }
  return (
    <button className="tt-btn" style={{ justifyContent: 'center' }} disabled={sending}>
      {sending ? 'Đang gửi…' : 'Triển khai'}
    </button>
  )
}

/** Only the Deployment running now or the one started here (`last`); older ones are in the history */
function Progress({ last, events, pull }: { last?: Ev; events: Ev[]; pull?: string }) {
  if (!last) {
    return (
      <Card title="Tiến trình">
        <div className="tt-empty">
          <strong>Chưa có lần triển khai nào đang chạy</strong>
          <span>Bấm Triển khai để bắt đầu; các bước hiện ở đây theo thời gian thực.</span>
          <a href="#/">Xem lịch sử triển khai</a>
        </div>
      </Card>
    )
  }
  return (
    <Card title={`Tiến trình #${last.id}`} aside={last.host}>
      <Log events={events} pull={pull} />
      {isDone(last) && (
        <div className="row" style={{ marginTop: 12 }}>
          <a className="tt-btn tt-btn--outline" href={`#/deployments/${last.id}`}>Chi tiết #{last.id}</a>
          {last.step === 'succeeded' && <a className="tt-btn tt-btn--outline" href={`#/apps/${encodeURIComponent(last.host)}`}>Xem ứng dụng</a>}
        </div>
      )}
      {last.step === 'failed' && (
        <div style={{ marginTop: 16 }}>
          <h3 className="tt-label" style={{ marginBottom: 8 }}>Nhật ký container: vì sao ứng dụng không chạy?</h3>
          <ContainerLogs key={last.id} id={last.id} />
        </div>
      )}
    </Card>
  )
}
