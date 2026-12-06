// #/  every App at a glance + recent Deployments of all Apps (a failed first deploy has no App yet)
import { appLink, shortDigest } from '../progress.ts'
import { Card, History, Status, type App, type Deployment } from '../ui.tsx'

export default function Apps({ apps, history }: { apps: App[]; history: Deployment[] }) {
  return (
    <div className="stack">
      <Card title="Ứng dụng" aside={<a className="tt-btn" href="#/deploy">Triển khai mới</a>}>
        {apps.length === 0 ? (
          <div className="tt-empty"><strong>Chưa có ứng dụng</strong><span>Triển khai một image để bắt đầu.</span></div>
        ) : (
          <div className="tt-scroll-x">
            <table>
              <thead><tr><th>Host</th><th>Phiên bản</th><th>Replicas</th><th>Lần triển khai cuối</th><th /></tr></thead>
              <tbody>
                {apps.map((a) => {
                  const ready = a.replicas.filter((r) => r.ready).length
                  const link = appLink(a.host)
                  return (
                    <tr key={a.host}>
                      <td><a href={`#/apps/${encodeURIComponent(a.host)}`}><strong>{a.host}</strong></a></td>
                      <td className="mono">{a.current?.image ?? '—'}
                        {a.current?.digest && <div className="tt-small" title={a.current.digest}>{shortDigest(a.current.digest.split('@')[1] ?? '')}</div>}
                      </td>
                      <td><span className={`tt-badge nowrap ${ready === a.replicas.length ? 'tt-badge--success' : 'tt-badge--warning'}`}>
                        {ready}/{a.replicas.length} Ready</span></td>
                      <td>{a.last && <a href={`#/deployments/${a.last.id}`} className="row"><span className="mono">#{a.last.id}</span><Status status={a.last.status} /></a>}</td>
                      <td className="row nowrap" style={{ justifyContent: 'flex-end' }}>
                        {link && <a className="tt-btn tt-btn--outline" href={link} target="_blank" rel="noreferrer">Mở</a>}
                        <a className="tt-btn tt-btn--outline" href={`#/deploy?host=${encodeURIComponent(a.host)}`}>Triển khai lại</a>
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>
        )}
      </Card>
      <Card title="Lịch sử triển khai" aside="Chọn một dòng để xem chi tiết">
        <History rows={history} withHost />
      </Card>
    </div>
  )
}
