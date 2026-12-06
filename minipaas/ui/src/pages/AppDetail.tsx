// #/apps/:host  one App: Version, Replicas, env names, its history; open / redeploy / delete
import { useEffect, useState } from 'react'
import { appLink } from '../progress.ts'
import { Card, ContainerLogs, History, Replicas, type App, type Deployment } from '../ui.tsx'

export default function AppDetail({ host, apps, history, onChanged }: {
  host: string; apps: App[]; history: Deployment[]; onChanged: () => void
}) {
  const app = apps.find((a) => a.host === host)
  const [rows, setRows] = useState<Deployment[]>([])
  const [error, setError] = useState('')

  // refetch whenever the global history changes (a Deployment started or ended)
  useEffect(() => {
    fetch(`/deployments?host=${encodeURIComponent(host)}`).then((r) => r.ok && r.json()).then((d) => d && setRows(d))
  }, [host, history])

  const remove = async () => {
    if (!confirm(`Xoá ứng dụng ${host}? Mọi replica bị dừng và xoá, request đang chạy bị cắt. Lịch sử vẫn được giữ.`)) return
    setError('')
    const err = await deleteApp(host)
    if (err) return setError(err)
    onChanged()
    location.hash = '#/'
  }

  const link = appLink(host)
  const deployHref = `#/deploy?host=${encodeURIComponent(host)}`
  return (
    <div className="stack">
      <Card title={host} aside={<a href="#/">← Ứng dụng</a>}>
        {!app ? <NotRunning deployHref={deployHref} /> : (
          <div className="stack" style={{ gap: 16 }}>
            <Facts app={app} />
            {error && <span className="tt-error" role="alert">{error}</span>}
            <div className="row">
              {link && <a className="tt-btn tt-btn--outline" href={link} target="_blank" rel="noreferrer">Mở</a>}
              <a className="tt-btn" href={deployHref}>Triển khai lại</a>
              <button className="tt-btn tt-btn--destructive" onClick={remove}>Xoá</button>
            </div>
          </div>
        )}
      </Card>
      {app?.current && (
        <Card title="Nhật ký ứng dụng" aside={`phiên bản #${app.current.id}`}><ContainerLogs key={app.current.id} id={app.current.id} /></Card>
      )}
      <Card title="Lịch sử triển khai" aside="Chọn một dòng để xem chi tiết">
        <History rows={rows} />
      </Card>
    </div>
  )
}

/** DELETE the App; the error to show, or '' when it is gone */
async function deleteApp(host: string): Promise<string> {
  const r = await fetch(`/apps/${encodeURIComponent(host)}`, { method: 'DELETE' }).catch(() => null)
  if (!r) return 'Không kết nối được minipaas.'
  if (r.status === 204) return ''
  if (r.status === 409) return 'Đang có một lần triển khai chạy. Chờ nó xong rồi xoá.'
  return `${r.status}: ${await r.text()}`
}

function NotRunning({ deployHref }: { deployHref: string }) {
  return (
    <div className="tt-empty"><strong>Ứng dụng không chạy</strong>
      <span>Chưa có lần triển khai nào thành công, hoặc ứng dụng đã bị xoá.</span>
      <a className="tt-btn" href={deployHref}>Triển khai</a></div>
  )
}

function Facts({ app }: { app: App }) {
  return (
    <dl className="facts">
      <dt>Phiên bản</dt>
      <dd className="mono">{app.current?.image ?? '—'}<div className="tt-small detail">{app.current?.digest}</div></dd>
      <dt>Port · Health path</dt><dd className="mono">{app.port ?? '—'} · {app.health_path}</dd>
      <dt>Replicas</dt><dd><Replicas replicas={app.replicas} /></dd>
      <dt>Biến môi trường</dt>
      <dd>{app.env_keys.length === 0 ? <span className="tt-small">Không có</span> : (
        <div className="row">{app.env_keys.map((k) => <span key={k} className="tt-badge tt-badge--outline mono">{k}</span>)}</div>
      )}<div className="tt-small">Chỉ hiện tên. Giá trị nằm trong Docker và được giữ khi triển khai lại.</div></dd>
    </dl>
  )
}
